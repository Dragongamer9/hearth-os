//! The picture and the sound encoded on this PC with GStreamer: the graphics card's encoder when there is one
//! (NVIDIA's NVENC, VA-API on AMD and Intel), the CPU's otherwise. Low-latency settings only: no B-frames, a constant
//! bitrate, a whole picture every two seconds and the moment the player asks for one.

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
        "appsrc name=src is-live=true format=time do-timestamp=true block=false max-buffers=2 leaky-type=downstream \
         caps=\"video/x-raw,format={src_format},width={sw},height={sh},framerate={fps}/1\" ! {widen}{flip}{prep} ! {e} name=enc ! {parse} ! {caps} ! \
         appsink name=out sync=false max-buffers=8 drop=false",
        e = enc.element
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
        "pipewiresrc name=pw target-object=gamescope always-copy=true do-timestamp=true ! queue max-size-buffers=2 leaky=downstream ! \
         {prep} ! {e} name=enc ! {parse} ! {caps} ! appsink name=out sync=false max-buffers=8 drop=false",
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

/// The low-latency settings for the encoder.
pub fn tune(enc: &gst::Element, kind: Kind, kbps: u32, fps: u32) {
    let gop = (fps * 2).to_string();
    let kb = kbps.to_string();
    match kind {
        Kind::Nvidia => {
            let _ = set_if(enc, "preset", "p1") || set_if(enc, "preset", "low-latency-hq") || set_if(enc, "preset", "low-latency");
            set_if(enc, "tune", "ultra-low-latency");
            set_if(enc, "zerolatency", "true");
            let _ = set_if(enc, "rc-mode", "cbr") || set_if(enc, "rc-mode", "cbr-ld-hq");
            set_if(enc, "bitrate", &kb);
            set_if(enc, "gop-size", &gop);
            set_if(enc, "bframes", "0");
            set_if(enc, "b-frames", "0");
            set_if(enc, "rc-lookahead", "0");
            set_if(enc, "aud", "false");
        }
        Kind::Va => {
            set_if(enc, "rate-control", "cbr");
            set_if(enc, "bitrate", &kb);
            set_if(enc, "key-int-max", &gop);
            set_if(enc, "b-frames", "0");
            set_if(enc, "ref-frames", "1");
            set_if(enc, "target-usage", "7");
        }
        Kind::Cpu => {
            set_if(enc, "tune", "zerolatency");
            set_if(enc, "speed-preset", "ultrafast");
            set_if(enc, "bitrate", &kb);
            set_if(enc, "key-int-max", &gop);
            set_if(enc, "bframes", "0");
        }
    }
}

/// The bitrate, changed while it runs.
pub fn set_kbps(enc: &gst::Element, kbps: u32) {
    set_if(enc, "bitrate", &kbps.to_string());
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
