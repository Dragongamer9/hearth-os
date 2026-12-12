//! What a stream asks a PC for (board 5's choices, and board 1's "Right now"): picture size, frame rate, bitrate,
//! video formats and sound, from your choices, this screen and whether you're home or away. Away from home with
//! "Lower it by itself" on: 1080p at 60 and up to 30 Mbps; Play at full quality skips that.

use crate::prefs::Prefs;

/// What the stream asks for: picture size, frame rate, bitrate (kbps), formats and sound.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub kbps: u32,
    pub hdr: bool,
    /// "av1", "hevc", "h264" in the order we'd like them.
    pub codecs: Vec<&'static str>,
    pub channels: u8,
    pub mic: bool,
    pub away: bool,
}

/// From your choices, this screen and where you are. Away from home with "lower it by itself" on: 1080p at 60, up to
/// 30 Mbps. Auto quality: about what Moonlight picks for the size and rate; Sharper doubles it, Smoother halves it.
pub fn want(p: &Prefs, screen: (u32, u32, u32), away: bool, full: bool) -> Want {
    let (sw, sh, shz) = screen;
    let (mut w, mut h) = match p.size.as_str() {
        "720p" => (1280, 720),
        "1080p" => (1920, 1080),
        "1440p" => (2560, 1440),
        "4k" => (3840, 2160),
        _ => (sw.max(640), sh.max(360)),
    };
    let mut fps = if p.fps == 0 { shz.clamp(30, 240) } else { p.fps };
    // Low signal (the owner, Dec 11, 2026: "lower video bit rate so i can actually connect and see stuff with low
    // signal"): 720p at 30 pictures a second and about 1 Mbps, which the PC lowers further (to 0.5 Mbps) if pictures
    // still get lost.
    let low = p.quality == "low";
    if low {
        if h > 720 { w = w * 720 / h; h = 720; }
        fps = fps.min(30);
    }
    let lower = away && p.away_lower && !full;
    if lower {
        if h > 1080 { w = w * 1080 / h; h = 1080; }
        fps = fps.min(60);
    }
    // Lowest latency (matching Moonlight; Low signal comes first): Moonlight's own stream for the lowest delay. At
    // most 1080p (each frame encodes, travels and decodes in less time), the frame rate this screen shows (a frame
    // every 8 ms at 120 Hz instead of 16), and Moonlight's bitrate for it (1080p 60: 20 Mbps).
    let fast = p.low_latency && !low;
    if fast && h > 1080 {
        w = w * 1080 / h;
        h = 1080;
    }
    let base = (w as u64 * h as u64 * fps as u64 / 10_000) as u32; // kbps: 1080p60 ≈ 12 Mbps, 4K60 ≈ 50, 4K120 ≈ 100
    let mut kbps = match p.quality.as_str() {
        _ if fast => (w as u64 * h as u64 * fps as u64 / 6_200) as u32,
        "sharper" => base * 2,
        "smoother" => base / 2,
        "low" => 1_000,
        _ => base,
    }
    .clamp(if low { 500 } else { 2_000 }, 150_000);
    if full && !low { kbps = (kbps * 3 / 2).min(150_000); }
    if lower { kbps = kbps.min(30_000); }
    let codecs = match p.codec.as_str() {
        "av1" => vec!["av1"],
        "hevc" => vec!["hevc"],
        "h264" => vec!["h264"],
        // Lowest latency: HEVC or H.264, the formats every graphics card encodes and decodes fastest.
        _ if fast => vec!["hevc", "h264"],
        _ => vec!["av1", "hevc", "h264"],
    };
    let channels = match p.sound.as_str() { "stereo" => 2, "surround" => 6, _ => 2 };
    Want { width: w & !1, height: h & !1, fps, kbps, hdr: p.hdr, codecs, channels, mic: p.mic, away }
}

/// "1080p", "1440p", "4K" (or width×height).
pub fn size_words(w: u32, h: u32) -> String {
    match h {
        720 => "720p".into(),
        1080 => "1080p".into(),
        1440 => "1440p".into(),
        2160 => "4K".into(),
        _ if w > h => format!("{h}p"),
        _ => format!("{w}×{h}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_stream_asks_for() {
        let p = Prefs::default();
        let home = want(&p, (2560, 1440, 144), false, false);
        assert_eq!((home.width, home.height, home.fps), (2560, 1440, 144));
        let away = want(&p, (2560, 1440, 144), true, false);
        assert_eq!((away.width, away.height, away.fps), (1920, 1080, 60));
        assert!(away.kbps <= 30_000 && away.kbps >= 10_000, "away: 1080p 60 at about 12 Mbps");
        let full = want(&p, (2560, 1440, 144), true, true);
        assert_eq!(full.height, 1440, "Play at full quality skips lowering it");
        let p2 = Prefs { size: "4k".into(), fps: 60, quality: "smoother".into(), codec: "hevc".into(), ..Prefs::default() };
        let s = want(&p2, (1920, 1080, 60), false, false);
        assert_eq!((s.width, s.height, s.codecs.clone()), (3840, 2160, vec!["hevc"]));
        assert!(s.kbps < want(&Prefs { quality: "sharper".into(), ..p2.clone() }, (1920, 1080, 60), false, false).kbps);
        assert_eq!(size_words(3840, 2160), "4K");
    }

    #[test]
    fn lowest_latency_asks_for_what_moonlight_does() {
        let p = Prefs { low_latency: true, ..Prefs::default() };
        let w = want(&p, (2560, 1440, 144), false, false);
        assert_eq!((w.width, w.height, w.fps), (1920, 1080, 144), "at most 1080p, at this screen's rate");
        assert_eq!(w.codecs, vec!["hevc", "h264"]);
        let m = want(&Prefs { fps: 60, ..p.clone() }, (1920, 1080, 60), false, false);
        assert!((19_000..=21_000).contains(&m.kbps), "1080p 60 at about 20 Mbps, Moonlight's: {}", m.kbps);
        // A chosen format and Low signal still win.
        assert_eq!(want(&Prefs { codec: "h264".into(), ..p.clone() }, (1920, 1080, 60), false, false).codecs, vec!["h264"]);
        assert_eq!(want(&Prefs { quality: "low".into(), ..p.clone() }, (2560, 1440, 144), true, false).kbps, 1_000);
        // Off (the default), nothing changes.
        assert_eq!(want(&Prefs::default(), (2560, 1440, 144), false, false).height, 1440);
    }

    #[test]
    fn low_signal_asks_for_little() {
        // The owner, Dec 11, 2026: connect and see something on a weak signal.
        let p = Prefs { quality: "low".into(), ..Prefs::default() };
        let w = want(&p, (2560, 1440, 144), true, false);
        assert_eq!((w.width, w.height, w.fps, w.kbps), (1280, 720, 30, 1_000));
        let full = want(&p, (2560, 1440, 144), true, true);
        assert_eq!(full.kbps, 1_000, "Play at full quality doesn't undo Low signal");
    }
}
