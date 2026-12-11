//! A PC's Sunshine, through Moonlight's own client code (moonlight-common-rust, GPL-3.0): pairing with no PIN to type
//! (this app makes the PIN and Hearth Link hands it to that PC's Sunshine), the games it offers and their art, and the
//! stream's settings from your choices (prefs.rs) and where you are (home or away).
//!
//! What's kept: this device's own identity for each PC (its certificate and key, made here) and that PC's certificate,
//! in ~/.local/share/nimbus/pc-remote-play/<pc>/, readable only by you (0600). Nothing of the PC's account, no
//! password, and the PIN is never written or logged.

use crate::link;
use moonlight_common::crypto::rustcrypto::RustCryptoBackend;
use moonlight_common::high::std::MoonlightHost;
use moonlight_common::http::pair::{PairPin, PairingCryptoBackend};
use moonlight_common::http::{ClientIdentifier, ClientSecret, ServerIdentifier, DEFAULT_HTTP_PORT};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Through Hearth's own client (client.rs): it reads the streamer's answer to the end (the Dec 9 "empty answer").
pub type Host = MoonlightHost<crate::client::HearthClient>;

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
pub fn connect(id: &str, addr: &str, me: &str, on_pin: impl Fn(String) + Send + 'static) -> Result<Host, String> {
    let (address, port) = split_addr(addr);
    let host = Host::new(address.clone(), port, Some(unique_id())).map_err(|e| format!("Couldn't reach its remote play: {e:?}"))?;
    let dir = dir_for(id);
    if let Some((c, k, s)) = load_identity(&dir) {
        if host.set_identity(c, k, s).is_ok() && host.is_paired().unwrap_or(false) && host.app_list().is_ok() {
            return Ok(host);
        }
        crate::log("that PC doesn't know this device any more; pairing again");
    }
    pair((address.to_string(), port), id, &dir, me, on_pin)?;
    let (c, k, s) = load_identity(&dir).ok_or("Couldn't keep this device's pairing")?;
    host.set_identity(c, k, s).map_err(|e| format!("Couldn't use this device's pairing: {e:?}"))?;
    Ok(host)
}

/// How long a PIN shown on screen waits to be typed on the PC before it gives up (never waiting forever).
pub const PIN_WAIT: Duration = Duration::from_secs(150);

fn pair(at: (String, u16), id: &str, dir: &Path, me: &str, on_pin: impl Fn(String) + Send + 'static) -> Result<(), String> {
    let crypto = RustCryptoBackend;
    let (c, k) = crypto.generate_client_identity().map_err(|e| format!("Couldn't make this device's key: {e:?}"))?;
    let (d, pin_text) = random_pin();
    let pin = PairPin::new(d[0], d[1], d[2], d[3]).ok_or("Couldn't make a PIN")?;
    // Your own PCs never show a PIN (the owner, Dec 5: "i dont want any pins for connections to my own PCs"): the PIN
    // always goes over Hearth Link, never on screen. Only a family member's PC that won't take it over Hearth Link
    // shows it, to type there (the owner, Dec 3: remote play to his dad's PC sat "waiting" forever).
    let family = !id.starts_with("ts:") && link::relation_of(id).is_some_and(|r| r != "mine");
    let target = match id.strip_prefix("ts:") {
        // One of your own Tailscale PCs under its Tailscale name: its Hearth Link self (Hearth Link pairs your
        // Tailscale devices by themselves within a minute, so a new one is waited for). An old Hearth Link here can't
        // pair it at all: that's said at once, with the fix, instead of after 75 seconds.
        Some(addr) => {
            let answer = link::tailnet_now();
            if link::too_old_for_tailscale(&answer) {
                return Err(link::OLD_LINK.to_string());
            }
            answer.ok().and_then(|v| link::paired_id(&v, addr)).or_else(|| wait_for_hearth_link(addr))
        }
        None => Some(id.to_string()),
    };
    if target.is_none() {
        let pc = id.trim_start_matches("ts:").split('.').next().unwrap_or("That PC");
        return Err(format!("{pc} isn't paired in Hearth Link yet. On {pc}, update Hearth Store (Updates) and open it once: Hearth Link restarts with its update and pairs your Tailscale devices by itself. Then Try again."));
    }
    // Sunshine takes the PIN only while our request waits there, so it goes over Hearth Link a moment after we ask.
    let me2 = me.to_string();
    let (sent_tx, sent_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut last = String::new();
        if let Some(target) = target {
            for _ in 0..4 {
                std::thread::sleep(Duration::from_millis(1500));
                match link::send_pin(&target, &pin_text, &me2) {
                    Ok(()) => { let _ = sent_tx.send(Ok(())); return; }
                    Err(e) => last = e,
                }
            }
        }
        if family {
            on_pin(pin_text);
        }
        let _ = sent_tx.send(Err(if last.is_empty() { "Hearth Link couldn't reach it".to_string() } else { last }));
    });
    // The pairing waits on the PC (for the PIN): at most PIN_WAIT, never forever.
    // (on its own connection, in its own thread, so it can be given up on)
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let at_name = at.0.clone();
    let me3 = me.to_string();
    std::thread::spawn(move || {
        let r = match Host::new(at.0, at.1, Some(unique_id())) {
            Ok(h) => match h.pair(&c, &k, me3, pin, crypto) {
                Ok(_) => h.identity().map(|(_, _, s)| (c, k, s)).ok_or_else(|| "That PC didn't say who it is".to_string()),
                Err(e) => Err(format!("{e:?}")),
            },
            Err(e) => Err(format!("{e:?}")),
        };
        let _ = done_tx.send(r);
    });
    let started = std::time::Instant::now();
    let mut sent: Option<Result<(), String>> = None;
    let paired = loop {
        if let Ok(r) = done_rx.recv_timeout(Duration::from_millis(300)) {
            break r;
        }
        if sent.is_none() {
            sent = sent_rx.try_recv().ok();
        }
        // Your own PC that Hearth Link couldn't hand the PIN to: say so now (no PIN shown, nothing to wait for).
        if let Some(Err(why)) = &sent {
            if !family {
                return Err(format!("That PC didn't take this device through Hearth Link ({why}). Check Hearth Link and Remote play are on there, then Try again."));
            }
        }
        if started.elapsed() > PIN_WAIT {
            break Err("timeout".into());
        }
    };
    let (c, k, s) = match paired {
        Ok(x) => x,
        Err(e) => {
            return Err(match (e.as_str(), sent) {
                ("timeout", _) if family => "Nobody typed the PIN on that PC in time. Try again and type the 4 numbers there: Settings › Remote play › Type Moonlight's PIN".to_string(),
                ("timeout", _) => "That PC didn't finish letting this device in. Check Remote play is on there, then Try again.".to_string(),
                // Plain words, never Moonlight's raw code (the owner's Dec 5 "Other(NoRootNode)")
                (_, Some(Err(why))) => format!("That PC didn't take this device through Hearth Link ({why}). Check Hearth Link and Remote play are on there, then Try again."),
                _ => {
                    crate::log(&format!("pairing failed: {e}"));
                    let name = link::name_of(id);
                    crate::pairing::failed(&e, &crate::pairing::pc_word(id, name.as_deref(), &at_name))
                }
            })
        }
    };
    save_identity(dir, &c, &k, &s).map_err(|e| format!("Couldn't keep this device's pairing: {e}"))
}

/// Your own Tailscale PC's Hearth Link id, waiting up to 75 seconds for Hearth Link to pair it (it pairs your
/// Tailscale devices by itself every minute).
fn wait_for_hearth_link(addr: &str) -> Option<String> {
    let started = std::time::Instant::now();
    loop {
        if let Some(id) = link::pair_now(addr).or_else(|| link::hearth_link_id_for(addr)) {
            return Some(id);
        }
        if started.elapsed() > Duration::from_secs(75) {
            return None;
        }
        std::thread::sleep(Duration::from_secs(8));
    }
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
    fn identities_stay_private() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x/client.key");
        write_private(&f, b"k").unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(dir_for("../../etc").file_name().unwrap(), "etc");
    }
}
