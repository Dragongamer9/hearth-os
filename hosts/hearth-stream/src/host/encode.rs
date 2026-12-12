//! The picture and the sound encoded on this PC with GStreamer: the graphics card's encoder when there is one
//! (NVIDIA's NVENC, VA-API on AMD and Intel), the CPU's otherwise.
//!
//! Low latency, the way Moonlight and Sunshine do it (the owner, Dec 12, 2026: "ours needs to be on par or be better
//! than theirs"): the fastest preset tuned for ultra-low latency, no B-frames and no look-ahead (nothing waits for a
//! later frame), a constant bitrate with a buffer of one frame (each frame is about the same size, so none takes
//! longer to send than the frame before: a whole picture every two seconds used to be ten times the size and arrived
//! late every time), and a whole picture only when the player asks for one (after a lost frame) instead of on a
//! timer. Raw frames wait in no queue: the newest one is encoded, an older one is dropped.
//!
//! HEARTH_STREAM_TUNING=before puts back the settings from before (to compare; the CI benchmark runs both).

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;

/// What GStreamer has here.
pub fn has(n: &str) -> bool {
    gst::ElementFactory::find(n).is_some()
}

/// An encoder: its element, the codec, and what it takes in.
#[derive(Debug, Clone, PartialEq)]
pub struct Enc {
    pub element: &'static str,
    pub codec: &'static str,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Nvidia,
    Va,
    Cpu,
}

/// Encoders in the order they're tried: the graphics card's first, HEVC before H.264.
pub const ENCODERS: &[(&str, &str, Kind)] = &[
    ("nvh265enc", "hevc", Kind::Nvidia),
    ("nvcudah265enc", "hevc", Kind::Nvidia),
    ("vah265enc", "hevc", Kind::Va),
    ("vah265lpenc", "hevc", Kind::Va),
    ("nvh264enc", "h264", Kind::Nvidia),
    ("nvcudah264enc", "h264", Kind::Nvidia),
    ("vah264enc", "h264", Kind::Va),
    ("vah264lpenc", "h264", Kind::Va),
    ("x264enc", "h264", Kind::Cpu),
];

/// The codecs this PC can encode, best first.
pub fn codecs(present: &dyn Fn(&str) -> bool) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for (e, c, _) in ENCODERS {
        if present(e) && !v.contains(c) {
            v.push(c);
        }
    }
    v
}

/// Every encoder to try, in order: the player's codecs in its order, and for each this PC's encoders best first. A
/// picture that can't be set up with one is tried with the next (the owner's RTX 5070, Dec 11, 2026: nvh265enc
/// wouldn't build, so HEVC failed every time while H.264 worked).
pub fn candidates(theirs: &[String], present: &dyn Fn(&str) -> bool) -> Vec<Enc> {
    let mut v = Vec::new();
    for want in theirs {
        for (e, c, k) in ENCODERS {
            if *c == want.as_str() && present(e) {
                v.push(Enc { element: e, codec: c, kind: *k });
            }
        }
    }
    v
}

/// The encoder for a codec.
pub fn encoder_for(codec: &str, present: &dyn Fn(&str) -> bool) -> Option<Enc> {
    ENCODERS.iter().find(|(e, c, _)| *c == codec && present(e)).map(|(e, c, k)| Enc { element: e, codec: c, kind: *k })
}

/// The pipeline's text: raw pictures in, the encoded stream out (byte-stream, one picture per buffer).
pub fn video_desc(enc: &Enc, src_format: &str, sw: u32, sh: u32, w: u32, h: u32, fps: u32, flipped: bool, present: &dyn Fn(&str) -> bool) -> String {
    let flip = if flipped { "videoflip method=vertical-flip ! " } else { "" };
    // 24-bit pixels (the NVIDIA desktop's BGR888) become 32-bit first: every encoder's upload takes those.
    let widen = if matches!(src_format, "RGB" | "BGR") { "videoconvert n-threads=4 ! video/x-raw,format=BGRx ! " } else { "" };
    let convert = if present("videoconvertscale") { "videoconvertscale" } else { "videoconvert ! videoscale" };
    let prep = match enc.kind {
        Kind::Nvidia if present("cudaupload") && present("cudaconvertscale") => {
            format!("cudaupload ! cudaconvertscale ! video/x-raw(memory:CUDAMemory),format=NV12,width={w},height={h}")
        }
        Kind::Va if present("vapostproc") => format!("vapostproc ! video/x-raw(memory:VAMemory),format=NV12,width={w},height={h}"),
        Kind::Cpu => format!("{convert} ! video/x-raw,format=I420,width={w},height={h}"),
        _ => format!("{convert} ! video/x-raw,format=NV12,width={w},height={h}"),
    };
    let (parse, caps) = if enc.codec == "hevc" {
        ("h265parse config-interval=-1", "video/x-h265,stream-format=byte-stream,alignment=au")
    } else {
        ("h264parse config-interval=-1", "video/x-h264,stream-format=byte-stream,alignment=au")
    };
    format!(
        "appsrc name=src is-live=true format=time do-timestamp=true block=false max-buffers={inq} leaky-type=downstream \
         caps=\"video/x-raw,format={src_format},width={sw},height={sh},framerate={fps}/1\" ! {widen}{flip}{prep} ! {e} name=enc ! {parse} ! {caps} ! \
         appsink name=out sync=false max-buffers={outq} drop=false enable-last-sample=false",
        e = enc.element,
        inq = if before() { 2 } else { 1 },
        outq = if before() { 8 } else { 2 },
    )
}

/// Game Mode's picture (docs/HEARTH-STREAM.md, Game Mode): gamescope's own PipeWire stream, the one Steam's Remote
/// Play and recording read, scaled to the size the player asked for (borders kept, never stretched).
pub fn gamescope_desc(enc: &Enc, w: u32, h: u32, present: &dyn Fn(&str) -> bool) -> String {
    let convert = if present("videoconvertscale") { "videoconvertscale add-borders=true" } else { "videoconvert ! videoscale add-borders=true" };
    let prep = match enc.kind {
        Kind::Nvidia if present("cudaupload") && present("cudaconvertscale") => {
            format!("cudaupload ! cudaconvertscale add-borders=true ! video/x-raw(memory:CUDAMemory),format=NV12,width={w},height={h}")
        }
        Kind::Va if present("vapostproc") => format!("vapostproc add-borders=true ! video/x-raw(memory:VAMemory),format=NV12,width={w},height={h}"),
        Kind::Cpu => format!("{convert} ! video/x-raw,format=I420,width={w},height={h}"),
        _ => format!("{convert} ! video/x-raw,format=NV12,width={w},height={h}"),
    };
    let (parse, caps) = if enc.codec == "hevc" {
        ("h265parse config-interval=-1", "video/x-h265,stream-format=byte-stream,alignment=au")
    } else {
        ("h264parse config-interval=-1", "video/x-h264,stream-format=byte-stream,alignment=au")
    };
    format!(
        "pipewiresrc name=pw target-object=gamescope always-copy=true do-timestamp=true ! \
         queue max-size-buffers=1 max-size-bytes=0 max-size-time=0 leaky=downstream ! \
         {prep} ! {e} name=enc ! {parse} ! {caps} ! appsink name=out sync=false max-buffers=2 drop=false enable-last-sample=false",
        e = enc.element
    )
}

/// Sets a property only when the element has it and the value reads as its type (encoders differ between GStreamer
/// versions; a missing one or an unknown choice is skipped, never a crash). Every value given is in range.
pub fn set_if(el: &gst::Element, name: &str, v: &str) -> bool {
    let Some(p) = el.find_property(name) else { return false };
    let Ok(val) = gst::glib::Value::deserialize(v, p.value_type()) else { return false };
    el.set_property_from_value(name, &val);
    true
}

/// The settings from before Dec 12, 2026 (HEARTH_STREAM_TUNING=before): compared against in CI.
pub fn before() -> bool {
    std::env::var("HEARTH_STREAM_TUNING").map(|v| v == "before").unwrap_or(false)
}

/// A frame's worth of bits (kilobits): the encoder's buffer (VBV / HRD / CPB) is one frame, as Sunshine's is.
pub fn one_frame_kbits(kbps: u32, fps: u32) -> u32 {
    kbps.div_ceil(fps.max(1)).max(1)
}

/// The encoder's settings, in the order they're set: each entry is a list of choices and the first one the encoder
/// has is used (names differ between GStreamer versions and between NVIDIA's two encoders).
pub fn settings(kind: Kind, kbps: u32, fps: u32, before: bool) -> Vec<Vec<(&'static str, String)>> {
    let kb = kbps.to_string();
    let one = one_frame_kbits(kbps, fps).to_string();
    let vbv_ms = 1000u32.div_ceil(fps.max(1)).to_string();
    let long_gop = (fps.max(1) * 30).to_string();
    let v = |x: &[(&'static str, &str)]| x.iter().map(|(k, v)| (*k, v.to_string())).collect::<Vec<_>>();
    if before {
        let gop = (fps * 2).to_string();
        return match kind {
            Kind::Nvidia => vec![
                v(&[("preset", "p1"), ("preset", "low-latency-hq"), ("preset", "low-latency")]),
                v(&[("tune", "ultra-low-latency")]),
                v(&[("zerolatency", "true")]),
                v(&[("rc-mode", "cbr"), ("rc-mode", "cbr-ld-hq")]),
                v(&[("bitrate", kb.as_str())]),
                v(&[("gop-size", gop.as_str())]),
                v(&[("bframes", "0")]),
                v(&[("b-frames", "0")]),
                v(&[("rc-lookahead", "0")]),
                v(&[("aud", "false")]),
            ],
            Kind::Va => vec![
                v(&[("rate-control", "cbr")]),
                v(&[("bitrate", kb.as_str())]),
                v(&[("key-int-max", gop.as_str())]),
                v(&[("b-frames", "0")]),
                v(&[("ref-frames", "1")]),
                v(&[("target-usage", "7")]),
            ],
            Kind::Cpu => vec![
                v(&[("tune", "zerolatency")]),
                v(&[("speed-preset", "ultrafast")]),
                v(&[("bitrate", kb.as_str())]),
                v(&[("key-int-max", gop.as_str())]),
                v(&[("bframes", "0")]),
            ],
        };
    }
    match kind {
        // NVENC (nvh265enc / nvh264enc and the newer nvcudah265enc / nvcudah264enc): P1 with the ultra-low-latency
        // tune, CBR with a one-frame VBV, an endless GOP (-1: a whole picture only when asked), no B-frames, no
        // look-ahead, no reordering delay.
        Kind::Nvidia => vec![
            v(&[("preset", "p1"), ("preset", "low-latency-hp"), ("preset", "low-latency-hq"), ("preset", "low-latency")]),
            v(&[("tune", "ultra-low-latency"), ("tune", "low-latency")]),
            v(&[("zerolatency", "true")]),
            v(&[("zero-reorder-delay", "true")]),
            v(&[("rc-mode", "cbr"), ("rc-mode", "cbr-ld-hq")]),
            v(&[("bitrate", kb.as_str())]),
            v(&[("max-bitrate", kb.as_str())]),
            v(&[("vbv-buffer-size", one.as_str())]),
            v(&[("gop-size", "-1")]),
            v(&[("bframes", "0")]),
            v(&[("b-frames", "0")]),
            v(&[("rc-lookahead", "0")]),
            v(&[("nonref-p", "false")]),
            v(&[("aud", "false")]),
        ],
        // VA-API (AMD, Intel): CBR, the fastest target usage, a one-frame coded picture buffer, the longest GOP it
        // allows (whole pictures come when asked), no B-frames, one reference frame.
        Kind::Va => vec![
            v(&[("rate-control", "cbr")]),
            v(&[("bitrate", kb.as_str())]),
            v(&[("cpb-size", one.as_str())]),
            v(&[("key-int-max", "1024")]),
            v(&[("b-frames", "0")]),
            v(&[("ref-frames", "1")]),
            v(&[("target-usage", "7")]),
        ],
        // x264 on the CPU: zerolatency (sliced threads, no look-ahead), ultrafast, a one-frame VBV (milliseconds).
        Kind::Cpu => vec![
            v(&[("tune", "zerolatency")]),
            v(&[("speed-preset", "ultrafast")]),
            v(&[("bitrate", kb.as_str())]),
            v(&[("vbv-buf-capacity", vbv_ms.as_str())]),
            v(&[("key-int-max", long_gop.as_str())]),
            v(&[("bframes", "0")]),
            v(&[("rc-lookahead", "0")]),
            v(&[("sync-lookahead", "0")]),
        ],
    }
}

/// The low-latency settings for the encoder (each choice set only when the encoder has it).
pub fn tune(enc: &gst::Element, kind: Kind, kbps: u32, fps: u32) {
    for choices in settings(kind, kbps, fps, before()) {
        for (k, v) in &choices {
            if set_if(enc, k, v) {
                break;
            }
        }
    }
}

/// The bitrate, changed while it runs (the one-frame buffer with it).
pub fn set_kbps(enc: &gst::Element, kind: Kind, kbps: u32, fps: u32) {
    set_if(enc, "bitrate", &kbps.to_string());
    if before() {
        return;
    }
    let one = one_frame_kbits(kbps, fps).to_string();
    match kind {
        Kind::Nvidia => {
            set_if(enc, "max-bitrate", &kbps.to_string());
            set_if(enc, "vbv-buffer-size", &one);
        }
        Kind::Va => {
            set_if(enc, "cpb-size", &one);
        }
        Kind::Cpu => {}
    }
}

pub struct Video {
    pub pipeline: gst::Pipeline,
    /// The pictures' way in (none for Game Mode: gamescope's stream feeds the encoder itself).
    pub src: Option<gst_app::AppSrc>,
    pub sink: gst_app::AppSink,
    pub enc: gst::Element,
}

pub fn video(desc: &str, kind: Kind, kbps: u32, fps: u32) -> Result<Video, String> {
    let el = gst::parse::launch(desc).map_err(|e| format!("The picture's encoder couldn't be set up ({e})"))?;
    let pipeline = el.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline".to_string())?;
    let src = pipeline.by_name("src").and_then(|e| e.downcast::<gst_app::AppSrc>().ok());
    let sink = pipeline.by_name("out").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or("no sink")?;
    let enc = pipeline.by_name("enc").ok_or("no encoder")?;
    tune(&enc, kind, kbps, fps);
    pipeline.set_state(gst::State::Playing).map_err(|e| format!("The picture's encoder couldn't start ({e})"))?;
    Ok(Video { pipeline, src, sink, enc })
}

/// Asks the encoder for a whole picture now.
pub fn force_key(sink: &gst_app::AppSink) {
    let ev = gstreamer_video::UpstreamForceKeyUnitEvent::builder().all_headers(true).build();
    let _ = sink.send_event(ev);
}

/// The sound: what this PC plays (its default output's monitor), as Opus at 48 kHz in 10 ms pieces.
pub fn audio_desc(monitor: Option<&str>, channels: u32) -> String {
    let ch = if channels >= 6 { 6 } else { 2 };
    let src = match monitor {
        Some(m) => format!("pulsesrc device=\"{m}\" buffer-time=20000 latency-time=10000"),
        None => "pipewiresrc stream-properties=\"props,stream.capture.sink=true\"".to_string(),
    };
    format!(
        "{src} ! queue max-size-time=40000000 leaky=downstream ! audioconvert ! audioresample ! audio/x-raw,rate=48000,channels={ch} ! \
         opusenc name=aenc ! appsink name=aout sync=false max-buffers=16 drop=true"
    )
}

pub struct Audio {
    pub pipeline: gst::Pipeline,
    pub sink: gst_app::AppSink,
}

pub fn audio(desc: &str) -> Result<Audio, String> {
    let el = gst::parse::launch(desc).map_err(|e| format!("The sound couldn't be set up ({e})"))?;
    let pipeline = el.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline".to_string())?;
    let sink = pipeline.by_name("aout").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or("no sink")?;
    if let Some(enc) = pipeline.by_name("aenc") {
        set_if(&enc, "frame-size", "10");
        set_if(&enc, "bitrate", "128000");
        let _ = set_if(&enc, "audio-type", "restricted-lowdelay") || set_if(&enc, "audio-type", "generic");
    }
    pipeline.set_state(gst::State::Playing).map_err(|e| format!("The sound couldn't start ({e})"))?;
    Ok(Audio { pipeline, sink })
}

/// The default output's monitor ("alsa_output....monitor"), through pactl when it's here.
pub fn default_monitor() -> Option<String> {
    let o = std::process::Command::new("pactl").arg("get-default-sink").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !s.is_empty() && !s.contains(['"', '\n'])).then(|| format!("{s}.monitor"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graphics_cards_encoder_first_and_hevc_before_h264() {
        let nv = |n: &str| ["nvh265enc", "nvh264enc", "x264enc", "cudaupload", "cudaconvertscale", "videoconvertscale"].contains(&n);
        assert_eq!(codecs(&nv), vec!["hevc", "h264"]);
        let e = encoder_for("hevc", &nv).unwrap();
        assert_eq!((e.element, e.kind), ("nvh265enc", Kind::Nvidia));
        let d = video_desc(&e, "BGRx", 2560, 1440, 1920, 1080, 60, false, &nv);
        assert!(d.contains("cudaupload ! cudaconvertscale"), "{d}");
        assert!(d.contains("nvh265enc name=enc ! h265parse config-interval=-1"), "{d}");
        assert!(d.contains("width=2560,height=1440,framerate=60/1"), "{d}");
        let d24 = video_desc(&e, "RGB", 2560, 1440, 1920, 1080, 60, false, &nv);
        assert!(d24.contains("format=RGB,width=2560") && d24.contains("videoconvert n-threads=4 ! video/x-raw,format=BGRx ! cudaupload"), "{d24}");
        let cpu = |n: &str| n == "x264enc";
        assert_eq!(codecs(&cpu), vec!["h264"]);
        let d = video_desc(&encoder_for("h264", &cpu).unwrap(), "BGRx", 1280, 800, 1280, 800, 30, true, &cpu);
        assert!(d.contains("videoflip") && d.contains("videoconvert ! videoscale ! video/x-raw,format=I420"), "{d}");
        assert!(encoder_for("av1", &cpu).is_none());
        let g = gamescope_desc(&encoder_for("hevc", &nv).unwrap(), 1280, 800, &nv);
        assert!(g.starts_with("pipewiresrc name=pw target-object=gamescope"), "{g}");
        assert!(g.contains("cudaconvertscale add-borders=true ! video/x-raw(memory:CUDAMemory),format=NV12,width=1280,height=800"), "{g}");
    }

    /// The value the encoder gets for `k` (the first choice that names it).
    fn val(s: &[Vec<(&'static str, String)>], k: &str) -> Option<String> {
        s.iter().flatten().find(|(n, _)| *n == k).map(|(_, v)| v.clone())
    }

    #[test]
    fn every_encoder_is_set_up_like_sunshine_for_the_lowest_delay() {
        // NVIDIA (the owner's RTX 5070): P1, ultra-low-latency, CBR, a one-frame VBV, an endless GOP, nothing that
        // waits for later frames.
        let nv = settings(Kind::Nvidia, 20_000, 60, false);
        assert_eq!(nv[0][0], ("preset", "p1".to_string()), "P1 first");
        assert_eq!(val(&nv, "tune").as_deref(), Some("ultra-low-latency"));
        assert_eq!(val(&nv, "rc-mode").as_deref(), Some("cbr"));
        assert_eq!(val(&nv, "bitrate").as_deref(), Some("20000"));
        assert_eq!(val(&nv, "vbv-buffer-size").as_deref(), Some("334"), "one frame: 20 Mbps / 60 fps");
        assert_eq!(val(&nv, "gop-size").as_deref(), Some("-1"), "a whole picture only when the player asks");
        for k in ["bframes", "b-frames", "rc-lookahead"] {
            assert_eq!(val(&nv, k).as_deref(), Some("0"), "{k}");
        }
        assert_eq!(val(&nv, "zerolatency").as_deref(), Some("true"));
        // VA-API (the laptop, the Ally, the Legion Go): CBR, fastest, a one-frame buffer, no B-frames.
        let va = settings(Kind::Va, 12_000, 120, false);
        assert_eq!(val(&va, "rate-control").as_deref(), Some("cbr"));
        assert_eq!(val(&va, "cpb-size").as_deref(), Some("100"));
        assert_eq!(val(&va, "b-frames").as_deref(), Some("0"));
        assert_eq!(val(&va, "target-usage").as_deref(), Some("7"));
        assert_eq!(val(&va, "key-int-max").as_deref(), Some("1024"));
        // x264 (no graphics card's encoder): zerolatency, ultrafast, a one-frame VBV in milliseconds.
        let cpu = settings(Kind::Cpu, 8_000, 30, false);
        assert_eq!(val(&cpu, "tune").as_deref(), Some("zerolatency"));
        assert_eq!(val(&cpu, "vbv-buf-capacity").as_deref(), Some("34"));
        assert_eq!(val(&cpu, "bframes").as_deref(), Some("0"));
        // The settings from before (HEARTH_STREAM_TUNING=before, for CI's comparison): a whole picture every 2 s.
        assert_eq!(val(&settings(Kind::Nvidia, 20_000, 60, true), "gop-size").as_deref(), Some("120"));
        assert_eq!(val(&settings(Kind::Nvidia, 20_000, 60, true), "vbv-buffer-size"), None);
        assert_eq!(one_frame_kbits(1_000, 30), 34);
        assert_eq!(one_frame_kbits(500, 0), 500);
    }

    #[test]
    fn frames_wait_in_no_queue() {
        let nv = |n: &str| ["nvh265enc", "cudaupload", "cudaconvertscale", "videoconvertscale", "pipewiresrc"].contains(&n);
        let e = encoder_for("hevc", &nv).unwrap();
        let d = video_desc(&e, "BGRx", 1920, 1080, 1920, 1080, 60, false, &nv);
        assert!(d.contains("max-buffers=1 leaky-type=downstream"), "only the newest raw frame waits: {d}");
        assert!(d.contains("appsink name=out sync=false max-buffers=2 drop=false"), "encoded frames are never dropped, nor piled up: {d}");
        let g = gamescope_desc(&e, 1280, 800, &nv);
        assert!(g.contains("queue max-size-buffers=1 max-size-bytes=0 max-size-time=0 leaky=downstream"), "{g}");
        assert!(g.contains("appsink name=out sync=false max-buffers=2"), "{g}");
    }

    #[test]
    fn every_encoder_is_tried_in_the_players_order_then_h264() {
        let nv = |n: &str| ["nvh265enc", "nvcudah265enc", "nvh264enc", "x264enc"].contains(&n);
        let order: Vec<&str> = candidates(&["hevc".to_string(), "h264".to_string()], &nv).iter().map(|e| e.element).collect();
        assert_eq!(order, vec!["nvh265enc", "nvcudah265enc", "nvh264enc", "x264enc"]);
        let only264: Vec<&str> = candidates(&["h264".to_string()], &nv).iter().map(|e| e.element).collect();
        assert_eq!(only264, vec!["nvh264enc", "x264enc"]);
    }

    #[test]
    fn sound_from_the_monitor_else_pipewire() {
        assert!(audio_desc(Some("alsa_output.pci.monitor"), 2).contains("pulsesrc device=\"alsa_output.pci.monitor\""));
        assert!(audio_desc(None, 2).contains("stream.capture.sink=true"));
        assert!(audio_desc(None, 6).contains("channels=6"));
    }
}
