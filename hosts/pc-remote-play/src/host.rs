//! A PC's Sunshine, through Moonlight's own client code (moonlight-common-rust, GPL-3.0): pairing with no PIN to type
//! (this app makes the PIN and Hearth Link hands it to that PC's Sunshine), the games it offers and their art, and the
//! stream's settings from your choices (prefs.rs) and where you are (home or away).
//!
//! What's kept: this device's own identity for each PC (its certificate and key, made here) and that PC's certificate,
//! in ~/.local/share/nimbus/pc-remote-play/<pc>/, readable only by you (0600). Nothing of the PC's account, no
//! password, and the PIN is never written or logged.

use crate::link;
use crate::prefs::Prefs;
use moonlight_common::crypto::rustcrypto::RustCryptoBackend;
use moonlight_common::high::std::MoonlightHost;
use moonlight_common::http::client::std::StdClient;
use moonlight_common::http::pair::{PairPin, PairingCryptoBackend};
use moonlight_common::http::{ClientIdentifier, ClientSecret, ServerIdentifier, DEFAULT_HTTP_PORT};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub type Host = MoonlightHost<StdClient>;

/// The folder for one PC's identity. The PC's Hearth Link id, kept to safe characters.
pub fn dir_for(id: &str) -> PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).take(64).collect();
    crate::home().join(".local/share/nimbus/pc-remote-play").join(if safe.is_empty() { "pc".into() } else { safe })
}

/// This device's id to every Sunshine (one per device, made once, kept beside the identities).
pub fn unique_id() -> String {
    let f = crate::home().join(".local/share/nimbus/pc-remote-play/unique-id");
    if let Ok(s) = std::fs::read_to_string(&f) {
        let s = s.trim().to_string();
        if s.len() == 16 && s.chars().all(|c| c.is_ascii_hexdigit()) { return s; }
    }
    let id: String = crate::random(8).iter().map(|b| format!("{b:02x}")).collect();
    let _ = write_private(&f, id.as_bytes());
    id
}

/// Writes a file only you can read, atomically (a .tmp beside it, then renamed).
pub fn write_private(p: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    if let Some(d) = p.parent() {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d)?;
    }
    let tmp = p.with_extension("tmp");
    {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    std::fs::rename(&tmp, p)
}

fn read_pem(p: &Path) -> Option<pem::Pem> {
    pem::parse(std::fs::read(p).ok()?).ok()
}

pub fn load_identity(dir: &Path) -> Option<(ClientIdentifier, ClientSecret, ServerIdentifier)> {
    Some((
        ClientIdentifier::from_pem(read_pem(&dir.join("client.pem"))?),
        ClientSecret::from_pem(read_pem(&dir.join("client.key"))?),
        ServerIdentifier::from_pem(read_pem(&dir.join("server.pem"))?),
    ))
}

fn save_identity(dir: &Path, c: &ClientIdentifier, k: &ClientSecret, s: &ServerIdentifier) -> std::io::Result<()> {
    write_private(&dir.join("client.pem"), pem::encode(&c.to_pem()).as_bytes())?;
    write_private(&dir.join("client.key"), pem::encode(&k.to_pem()).as_bytes())?;
    write_private(&dir.join("server.pem"), pem::encode(&s.to_pem()).as_bytes())
}

/// A random 4-digit PIN from the kernel.
pub fn random_pin() -> ([u8; 4], String) {
    let r = crate::random(4);
    let d = [r[0] % 10, r[1] % 10, r[2] % 10, r[3] % 10];
    (d, d.iter().map(|x| x.to_string()).collect())
}

/// Splits "host" or "host:port" (IPv6 in brackets) into the address and the HTTP port.
pub fn split_addr(a: &str) -> (String, u16) {
    if let Some(rest) = a.strip_prefix('[') {
        if let Some((h, p)) = rest.split_once(']') {
            let port = p.strip_prefix(':').and_then(|x| x.parse().ok()).unwrap_or(DEFAULT_HTTP_PORT);
            return (h.to_string(), port);
        }
    }
    if a.matches(':').count() == 1 {
        let (h, p) = a.split_once(':').unwrap();
        return (h.to_string(), p.parse().unwrap_or(DEFAULT_HTTP_PORT));
    }
    (a.to_string(), DEFAULT_HTTP_PORT)
}

/// Reaches a PC's Sunshine and signs in with this device's identity for it, pairing first if there is none (or the
/// PC forgot it). `me` is this device's name, the one Sunshine shows under its paired devices.
pub fn connect(id: &str, addr: &str, me: &str) -> Result<Host, String> {
    let (address, port) = split_addr(addr);
    let host = Host::new(address, port, Some(unique_id())).map_err(|e| format!("Couldn't reach its remote play: {e:?}"))?;
    let dir = dir_for(id);
    if let Some((c, k, s)) = load_identity(&dir) {
        if host.set_identity(c, k, s).is_ok() && host.is_paired().unwrap_or(false) && host.app_list().is_ok() {
            return Ok(host);
        }
        crate::log("that PC doesn't know this device any more; pairing again");
    }
    pair(&host, id, &dir, me)?;
    Ok(host)
}

fn pair(host: &Host, id: &str, dir: &Path, me: &str) -> Result<(), String> {
    let crypto = RustCryptoBackend;
    let (c, k) = crypto.generate_client_identity().map_err(|e| format!("Couldn't make this device's key: {e:?}"))?;
    let (d, pin_text) = random_pin();
    let pin = PairPin::new(d[0], d[1], d[2], d[3]).ok_or("Couldn't make a PIN")?;
    // Sunshine takes the PIN only while our request waits there, so it goes over Hearth Link a moment after we ask.
    let (id2, me2) = (id.to_string(), me.to_string());
    let sender = std::thread::spawn(move || {
        let mut last = String::new();
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(1500));
            match link::send_pin(&id2, &pin_text, &me2) {
                Ok(()) => return Ok(()),
                Err(e) => last = e,
            }
        }
        Err(last)
    });
    let paired = host.pair(&c, &k, me.to_string(), pin, crypto);
    let sent = sender.join().unwrap_or_else(|_| Err("stopped".into()));
    if let Err(e) = paired {
        return Err(match sent {
            Err(why) => format!("That PC didn't take this device ({why})"),
            Ok(()) => format!("That PC didn't take this device ({e:?})"),
        });
    }
    let (_, _, s) = host.identity().ok_or("That PC didn't say who it is")?;
    save_identity(dir, &c, &k, &s).map_err(|e| format!("Couldn't keep this device's pairing: {e}"))
}

/// One of the games a PC's Sunshine offers (Desktop and Steam Big Picture are Sunshine's own two).
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: u32,
    pub title: String,
    pub hdr: bool,
}

impl Game {
    pub fn is_desktop(&self) -> bool {
        self.title.eq_ignore_ascii_case("desktop")
    }
    pub fn is_big_picture(&self) -> bool {
        let t = self.title.to_ascii_lowercase();
        t.contains("big picture") || t == "steam"
    }
}

pub fn games(host: &Host) -> Result<Vec<Game>, String> {
    let apps = host.app_list().map_err(|e| format!("Couldn't get its games: {e:?}"))?;
    Ok(apps.into_iter().map(|a| Game { id: a.id.0, title: a.title, hdr: a.is_hdr_supported }).collect())
}

/// A game's art (PNG), or None.
pub fn art(host: &Host, id: u32) -> Option<Vec<u8>> {
    host.request_app_image(moonlight_common::AppId(id)).ok().filter(|b| b.len() > 64)
}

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
    let lower = away && p.away_lower && !full;
    if lower {
        if h > 1080 { w = w * 1080 / h; h = 1080; }
        fps = fps.min(60);
    }
    let base = (w as u64 * h as u64 * fps as u64 / 100_000) as u32; // 1080p60 ≈ 12 Mbps, 4K60 ≈ 50
    let mut kbps = match p.quality.as_str() {
        "sharper" => base * 2,
        "smoother" => base / 2,
        _ => base,
    }
    .clamp(2_000, 150_000);
    if full { kbps = (kbps * 3 / 2).min(150_000); }
    if lower { kbps = kbps.min(30_000); }
    let codecs = match p.codec.as_str() {
        "av1" => vec!["av1"],
        "hevc" => vec!["hevc"],
        "h264" => vec!["h264"],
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
        _ => format!("{w}×{h}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(split_addr("100.64.1.2"), ("100.64.1.2".into(), 47989));
        assert_eq!(split_addr("pc.tail1234.ts.net:48000"), ("pc.tail1234.ts.net".into(), 48000));
        assert_eq!(split_addr("[fd7a:115c::1]:47989"), ("fd7a:115c::1".into(), 47989));
        assert_eq!(split_addr("fd7a:115c::1"), ("fd7a:115c::1".into(), 47989));
    }

    #[test]
    fn pins_are_four_digits() {
        for _ in 0..50 {
            let (d, s) = random_pin();
            assert_eq!(s.len(), 4);
            assert!(d.iter().all(|x| *x < 10) && PairPin::new(d[0], d[1], d[2], d[3]).is_some());
        }
    }

    #[test]
    fn what_the_stream_asks_for() {
        let p = Prefs::default();
        let home = want(&p, (2560, 1440, 144), false, false);
        assert_eq!((home.width, home.height, home.fps), (2560, 1440, 144));
        let away = want(&p, (2560, 1440, 144), true, false);
        assert_eq!((away.width, away.height, away.fps), (1920, 1080, 60));
        assert!(away.kbps <= 30_000);
        let full = want(&p, (2560, 1440, 144), true, true);
        assert_eq!(full.height, 1440, "Play at full quality skips lowering it");
        let p2 = Prefs { size: "4k".into(), fps: 60, quality: "smoother".into(), codec: "hevc".into(), ..Prefs::default() };
        let s = want(&p2, (1920, 1080, 60), false, false);
        assert_eq!((s.width, s.height, s.codecs.clone()), (3840, 2160, vec!["hevc"]));
        assert!(s.kbps < want(&Prefs { quality: "sharper".into(), ..p2.clone() }, (1920, 1080, 60), false, false).kbps);
        assert_eq!(size_words(3840, 2160), "4K");
    }

    #[test]
    fn identities_stay_private() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x/client.key");
        write_private(&f, b"k").unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(dir_for("../../etc").file_name().unwrap(), "etc");
    }
}
