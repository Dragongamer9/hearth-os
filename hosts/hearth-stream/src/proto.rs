//! The control stream: everything but the picture and the sound. One message per frame: a 4-byte big-endian length,
//! then that many bytes of JSON. Small, plain and easy to log (Send logs shows the step that failed).

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

/// This protocol's version. A host refuses a player with a different major version in words, never silently.
pub const VERSION: u32 = 1;
/// The biggest message either side accepts (a pasted text is the biggest thing sent).
pub const MAX_MSG: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Msg {
    /// Player → host, first: what it wants and can show.
    #[serde(rename_all = "camelCase")]
    Hello {
        v: u32,
        /// The player's device name (shown on the PC: who is connected).
        name: String,
        width: u32,
        height: u32,
        fps: u32,
        kbps: u32,
        /// What it can decode, best first: "hevc", "h264", "av1".
        codecs: Vec<String>,
        channels: u32,
    },
    /// Host → player: the stream is starting with these.
    #[serde(rename_all = "camelCase")]
    Ready { codec: String, width: u32, height: u32, fps: u32, kbps: u32, screen: String, encoder: String },
    /// Either way: it can't go on. `step`: 1 reaching the PC, 2 letting this device in, 3 starting, 4 the picture,
    /// 5 the sound, 6 the controls. `why` is plain words.
    Fail { step: u8, why: String },
    /// Player → host: a picture was lost; send a whole one now.
    Keyframe,
    /// Player → host, once a second: what arrived.
    #[serde(rename_all = "camelCase")]
    Stats { frames: u32, lost: u32, kbps: u32 },
    /// Host → player: the bitrate it moved to (it lowers it by itself when frames are lost, and raises it back).
    Bitrate { kbps: u32 },
    /// Either way: a round trip (milliseconds, the sender's clock, echoed back unchanged).
    Ping { ms: u64 },
    /// The answer: `ms` echoed back, and (a host from Dec 12, 2026 on) `us`, the host's own clock when it answered
    /// (microseconds since 1970), so the player can line up the two clocks and time each frame from the PC's screen.
    Pong {
        ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        us: Option<u64>,
    },
    /// Host → player, once a second: how long the PC's part of each frame took, on average over the last second
    /// (microseconds): reading the screen, encoding it, and cutting it into datagrams and sending them. The player
    /// shows it with its own part (the network, decoding, showing) as Latency in Stats.
    #[serde(rename_all = "camelCase")]
    Timing { capture_us: u32, encode_us: u32, send_us: u32, frames: u32 },
    /// Player → host: the keyboard (Linux key codes, keys.rs).
    Key { code: u16, down: bool },
    /// Player → host: the mouse moved by this much.
    Move { dx: i32, dy: i32 },
    /// Player → host: the pointer is at x, y of a w × h picture.
    At { x: i32, y: i32, w: i32, h: i32 },
    /// Player → host: 1 left, 2 middle, 3 right, 4 and 5 the side buttons.
    Button { b: u8, down: bool },
    /// Player → host: the wheel (positive is up), in notches.
    Scroll { v: i32 },
    /// Player → host: text typed on a keyboard with no keys of its own (an on-screen one).
    Text { s: String },
    /// Player → host: the controller, all of it (buttons as `media::pad` flags, sticks -32768..32767 with up
    /// positive, triggers 0..255).
    #[serde(rename_all = "camelCase")]
    Pad { buttons: u32, lt: u8, rt: u8, lx: i16, ly: i16, rx: i16, ry: i16 },
    /// Host → player: the controller's rumble (0..65535 each).
    Rumble { low: u16, high: u16 },
    /// Host → player: a game has the mouse on the PC now (true: it hides the pointer to look around), the pointer shows
    /// (false), or it can't tell (null). A player from before Dec 24, 2026 skips it.
    Pointer { game: Option<bool> },
    /// Either way: the end, on purpose.
    Bye,
}

/// Writes one message.
pub fn write_msg(w: &mut impl Write, m: &Msg) -> std::io::Result<()> {
    let b = serde_json::to_vec(m).map_err(std::io::Error::other)?;
    if b.len() > MAX_MSG {
        return Err(std::io::Error::other("message too big"));
    }
    let mut out = Vec::with_capacity(4 + b.len());
    out.extend_from_slice(&(b.len() as u32).to_be_bytes());
    out.extend_from_slice(&b);
    w.write_all(&out)?;
    w.flush()
}

/// Reads one message (an unknown message is an error the reader can skip: `Ok(None)`).
pub fn read_msg(r: &mut impl Read) -> std::io::Result<Option<Msg>> {
    let mut n = [0u8; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_be_bytes(n) as usize;
    if n > MAX_MSG {
        return Err(std::io::Error::other("message too big"));
    }
    let mut b = vec![0u8; n];
    r.read_exact(&mut b)?;
    Ok(serde_json::from_slice(&b).ok())
}

/// The codec both sides use: the player's first that the host can encode ("" when none).
pub fn pick_codec(player: &[String], host: &[&str]) -> String {
    player.iter().find(|c| host.contains(&c.as_str())).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_go_both_ways_and_read_as_sent() {
        let all = vec![
            Msg::Hello { v: VERSION, name: "chris-hearth-laptop".into(), width: 1920, height: 1080, fps: 60, kbps: 20000, codecs: vec!["hevc".into(), "h264".into()], channels: 2 },
            Msg::Ready { codec: "hevc".into(), width: 1920, height: 1080, fps: 60, kbps: 20000, screen: "DP-1".into(), encoder: "nvh265enc".into() },
            Msg::Fail { step: 4, why: "No screen to show".into() },
            Msg::Keyframe,
            Msg::Pad { buttons: 0x1000, lt: 0, rt: 255, lx: -32768, ly: 32767, rx: 0, ry: 0 },
            Msg::Text { s: "héllo".into() },
            Msg::Pointer { game: Some(true) },
            Msg::Pointer { game: None },
            Msg::Pong { ms: 5, us: Some(1_765_000_000_000_000) },
            Msg::Pong { ms: 6, us: None },
            Msg::Timing { capture_us: 2100, encode_us: 3300, send_us: 150, frames: 60 },
            Msg::Bye,
        ];
        let mut buf = Vec::new();
        for m in &all {
            write_msg(&mut buf, m).unwrap();
        }
        let mut r = std::io::Cursor::new(buf);
        for m in &all {
            assert_eq!(read_msg(&mut r).unwrap().as_ref(), Some(m));
        }
    }

    #[test]
    fn a_message_from_a_newer_player_is_skipped_not_fatal() {
        let mut buf = Vec::new();
        let b = br#"{"t":"somethingNew","x":1}"#;
        buf.extend_from_slice(&(b.len() as u32).to_be_bytes());
        buf.extend_from_slice(b);
        write_msg(&mut buf, &Msg::Keyframe).unwrap();
        let mut r = std::io::Cursor::new(buf);
        assert_eq!(read_msg(&mut r).unwrap(), None);
        assert_eq!(read_msg(&mut r).unwrap(), Some(Msg::Keyframe));
    }

    #[test]
    fn an_older_hosts_pong_still_reads_and_timing_is_skippable() {
        // A host from before Dec 12, 2026 answers {"t":"pong","ms":5}: no clock of its own, never an error.
        assert_eq!(serde_json::from_str::<Msg>(r#"{"t":"pong","ms":5}"#).unwrap(), Msg::Pong { ms: 5, us: None });
        // An older player (or Hearth TV's) skips Timing like any message it doesn't know.
        let mut buf = Vec::new();
        write_msg(&mut buf, &Msg::Timing { capture_us: 1, encode_us: 2, send_us: 3, frames: 4 }).unwrap();
        let text = String::from_utf8_lossy(&buf[4..]).to_string();
        assert!(text.contains("\"captureUs\":1") && text.contains("\"t\":\"timing\""), "{text}");
    }

    #[test]
    fn a_huge_length_is_refused() {
        let mut r = std::io::Cursor::new((MAX_MSG as u32 + 1).to_be_bytes().to_vec());
        assert!(read_msg(&mut r).is_err());
    }

    #[test]
    fn codec_is_the_players_first_the_host_has() {
        let p = vec!["av1".to_string(), "hevc".to_string(), "h264".to_string()];
        assert_eq!(pick_codec(&p, &["h264", "hevc"]), "hevc");
        assert_eq!(pick_codec(&p, &["vp9"]), "");
    }
}
