//! The player's picture pipeline, as GStreamer text (no GStreamer here: PC Remote Play and the CI benchmark,
//! `hearth-stream-bench`, build it from this one description, so CI times exactly what plays on a device).
//!
//! Latency (the owner, Dec 12, 2026: "ours needs to be on par or be better than" Moonlight): nothing in it waits or
//! keeps a backlog. The encoded frames go straight into the parser and the decoder (no jitter buffer: a frame is
//! decoded the moment its last datagram arrives); the decoder decodes each frame on its own (a CPU decoder works
//! on slices of one frame, never several frames at once, which would hold frames back); after it only the newest
//! picture is kept (`queue` and `appsink` keep one and drop older ones); and nothing syncs to a clock (`sync=false`:
//! shown the moment it's ready).

/// The decoding and scaling pipeline: encoded frames in through `appsrc name=src`, RGBA pictures of `w` × `h` out of
/// `appsink name=pic`. `vapostproc`: scale on the graphics card (VA-API) when this device has it.
pub fn video_desc(codec: &str, w: u32, h: u32, vapostproc: bool) -> String {
    let (caps, parse) = if codec == "hevc" {
        ("video/x-h265,stream-format=byte-stream,alignment=au", "h265parse")
    } else {
        ("video/x-h264,stream-format=byte-stream,alignment=au", "h264parse")
    };
    let scale = if vapostproc { "vapostproc" } else { "videoconvertscale" };
    format!(
        "appsrc name=src is-live=true format=time do-timestamp=true min-latency=0 caps=\"{caps}\" ! {parse} ! decodebin name=dec ! \
         queue max-size-buffers=1 max-size-bytes=0 max-size-time=0 leaky=downstream ! {scale} ! videoconvert ! \
         video/x-raw,format=RGBA,width={w},height={h},pixel-aspect-ratio=1/1 ! \
         appsink name=pic sync=false max-buffers=1 drop=true enable-last-sample=false qos=false"
    )
}

/// What a decoder decodebin picked is set to, for the lowest delay (set only when it has that setting: names differ
/// between GStreamer versions). FFmpeg's decoders (avdec_*) decode with several frames in flight by default (frame
/// threads: each thread holds a frame back); slices keep them to one frame. The VA-API and NVIDIA decoders need
/// nothing.
pub fn decoder_props(factory: &str) -> &'static [(&'static str, &'static str)] {
    if factory.starts_with("avdec_") {
        &[("thread-type", "slice"), ("max-threads", "4"), ("output-corrupt", "false")]
    } else {
        &[]
    }
}

/// The element decodebin added is the decoder itself (not a parser, a queue or decodebin's own parts).
pub fn is_decoder(factory: &str) -> bool {
    (factory.ends_with("dec") || factory.starts_with("avdec_")) && !factory.starts_with("decodebin") && !factory.contains("parse")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_keeps_no_backlog() {
        let d = video_desc("hevc", 1920, 1080, true);
        assert!(d.starts_with("appsrc name=src is-live=true"), "{d}");
        assert!(d.contains("h265parse ! decodebin"), "{d}");
        assert!(d.contains("queue max-size-buffers=1 max-size-bytes=0 max-size-time=0 leaky=downstream ! vapostproc"), "{d}");
        assert!(d.contains("appsink name=pic sync=false max-buffers=1 drop=true"), "{d}");
        assert!(d.contains("width=1920,height=1080"), "{d}");
        assert!(!d.contains("jitterbuffer") && !d.contains("sync=true"), "{d}");
        let c = video_desc("h264", 1280, 800, false);
        assert!(c.contains("h264parse ! decodebin") && c.contains("! videoconvertscale !"), "{c}");
    }

    #[test]
    fn a_cpu_decoder_decodes_one_frame_at_a_time() {
        assert!(decoder_props("avdec_h265").contains(&("thread-type", "slice")));
        assert!(decoder_props("avdec_h264").contains(&("thread-type", "slice")));
        assert!(decoder_props("vah265dec").is_empty());
        assert!(is_decoder("avdec_h264") && is_decoder("vah265dec") && is_decoder("openh264dec"));
        assert!(!is_decoder("decodebin") && !is_decoder("h265parse") && !is_decoder("multiqueue"));
    }
}
