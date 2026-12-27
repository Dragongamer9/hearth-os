//! An Android phone's live screen, its sound and its mic, through scrcpy (Apache-2.0, github.com/Genymobile/scrcpy) and adb.
//! Neither is built in: "Get it" (phone-get) fetches scrcpy's own release into your own folder, checked against the hash
//! below before anything of it is opened; it has adb and the small program for the phone with it. A scrcpy 3 of your own
//! system is used too.
//!
//! The picture in the panel (phone-screen): scrcpy's phone program sends H.264, ffmpeg turns it into pictures, and each new one
//! is a small file in memory the panel shows. Clicks and typing go back over scrcpy's own control connection, so they land
//! at once. At most 15 pictures a second, none while nothing moves; all of it ends when standard input closes.
//! adb runs a server of its own: on a port of its own here (5038), so it can be ended without touching one you use.

use super::{data_dir, line, no, output, run_dir, runs, text, tied, which};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const VERSION: &str = "3.3.4";
/// From scrcpy's own doc/linux.md at v3.3.4.
const SHA256: &str = "0305d98c06178c67e12427bbf340c436d0d58c9e2a39bf9ffbbf8f54d7ef95a5";
const ADB_PORT: &str = "5038";
const FPS: u32 = 15;

struct Tools {
    scrcpy: PathBuf,
    adb: PathBuf,
    server: PathBuf,
    version: String,
}
fn dir() -> PathBuf {
    data_dir().join("hearth/phone-screen")
}
fn find() -> Option<Tools> {
    let d = dir();
    let own = Tools { scrcpy: d.join("scrcpy"), adb: d.join("adb"), server: d.join("scrcpy-server"), version: VERSION.into() };
    if runs(&own.scrcpy) && runs(&own.adb) && own.server.is_file() {
        return Some(own);
    }
    // the system's: only the generation whose way of talking to the phone is known here
    let (scrcpy, adb) = (which("scrcpy")?, which("adb")?);
    let version = output(tied(&scrcpy).arg("--version"))?.split_whitespace().nth(1)?.to_string();
    let server = [scrcpy.parent()?.with_file_name("share/scrcpy/scrcpy-server"), PathBuf::from("/usr/share/scrcpy/scrcpy-server")].into_iter().find(|p| p.is_file())?;
    version.starts_with("3.").then_some(Tools { scrcpy, adb, server, version })
}
impl Tools {
    fn adb(&self) -> Command {
        let mut c = tied(&self.adb);
        c.env("ANDROID_ADB_SERVER_PORT", ADB_PORT);
        c
    }
    fn on(&self, serial: &str) -> Command {
        let mut c = self.adb();
        c.args(["-s", serial]);
        c
    }
    fn scrcpy(&self, serial: &str) -> Command {
        let mut c = tied(&self.scrcpy);
        c.env("ANDROID_ADB_SERVER_PORT", ADB_PORT).env("ADB", &self.adb).env("SCRCPY_SERVER_PATH", &self.server).args(["-s", serial]);
        c
    }
}
const NOT_HERE: &str = "The live screen isn't set up on this PC yet.";

/// What's here, and the phones adb sees: {serial, name, state: "device" | "unauthorized" | "offline"}.
pub fn tools() -> Value {
    let Some(t) = find() else { return json!({ "ok": true, "here": false, "picture": which("ffmpeg").is_some(), "phones": [] }) };
    let l = output(t.adb().args(["devices", "-l"])).unwrap_or_default();
    json!({ "ok": true, "here": true, "version": t.version, "picture": which("ffmpeg").is_some(), "phones": phones(&l) })
}
fn phones(l: &str) -> Vec<Value> {
    l.lines()
        .filter(|l| !l.starts_with("List of") && !l.starts_with('*'))
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (serial, state) = (w.next()?, w.next()?);
            let name = w.find_map(|x| x.strip_prefix("model:")).unwrap_or("").replace('_', " ");
            Some(json!({ "serial": serial, "state": state, "name": name, "wifi": serial.contains(':') || serial.contains("._adb") }))
        })
        .collect()
}

/// scrcpy's own release into your folder. Nothing of it is unpacked unless it's exactly the file Hearth checked.
pub fn get() -> Value {
    if std::env::consts::ARCH != "x86_64" {
        return no("scrcpy's ready-made Linux version is only for ordinary PCs.");
    }
    let d = dir();
    let new = d.with_extension("new");
    let _ = std::fs::remove_dir_all(&new);
    if let Err(e) = std::fs::create_dir_all(&new) {
        return no(format!("There's nowhere to put it ({e})."));
    }
    let r = (|| -> Result<(), String> {
        let name = format!("scrcpy-linux-x86_64-v{VERSION}");
        let url = std::env::var("HEARTH_SCRCPY_URL").unwrap_or_else(|_| format!("https://github.com/Genymobile/scrcpy/releases/download/v{VERSION}/{name}.tar.gz"));
        let tar = new.join("scrcpy.tar.gz");
        line(&json!({ "step": "Getting scrcpy (13 MB)" }));
        let ok = tied("curl").args(["-fsSL", "--retry", "2", "-m", "600", "-o"]).arg(&tar).arg(&url).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return Err("It couldn't be fetched. Is the PC online?".into());
        }
        line(&json!({ "step": "Checking it" }));
        let sum = output(tied("sha256sum").arg(&tar)).unwrap_or_default();
        if sum.split_whitespace().next() != Some(SHA256) {
            return Err("What came isn't the file Hearth checked, so nothing was installed.".into());
        }
        let ok = tied("tar").arg("-xzf").arg(&tar).arg("-C").arg(&new).args(["--strip-components=1", "--no-same-owner"]).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        let _ = std::fs::remove_file(&tar);
        if !ok || !["scrcpy", "adb"].iter().all(|f| runs(&new.join(f))) || !new.join("scrcpy-server").is_file() {
            return Err("It couldn't be unpacked.".into());
        }
        std::fs::write(new.join("ABOUT.txt"), format!("scrcpy {VERSION} (and the adb that comes with it), from github.com/Genymobile/scrcpy.\nscrcpy: Copyright Genymobile and Romain Vimont, Apache License 2.0: http://www.apache.org/licenses/LICENSE-2.0\nadb: the Android Open Source Project, Apache License 2.0.\nHearth's side panel uses it for a phone's live screen. Removing this folder removes it.\n")).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&d);
        std::fs::rename(&new, &d).map_err(|e| format!("It couldn't be put in place ({e})."))
    })();
    let _ = std::fs::remove_dir_all(&new);
    match r {
        Ok(()) => json!({ "ok": true }),
        Err(e) => no(e),
    }
}

/// "192.168.1.5:37123" on a home network (or the Hearth one); None for anything else.
fn address(a: &str) -> Option<SocketAddrV4> {
    let s: SocketAddrV4 = a.trim().parse().ok()?;
    (s.port() > 0 && (s.ip().is_private() || s.ip().is_link_local() || s.ip().is_loopback())).then_some(s)
}
/// The phone's "Pair device with pairing code": its address and the six numbers (which go to adb by hand, not on its command line).
pub fn pair(v: &Value) -> Value {
    let Some(t) = find() else { return no(NOT_HERE) };
    let Some(a) = address(&text(v, "address")) else { return no("Write the address as the phone shows it, like 192.168.1.20:37123.") };
    let code: String = text(v, "code").chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return no("The code is the six numbers the phone shows.");
    }
    let mut c = t.adb();
    let r = c.args(["pair", &a.to_string()]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().and_then(|mut p| {
        if let Some(mut i) = p.stdin.take() {
            let _ = writeln!(i, "{code}");
        }
        p.wait_with_output()
    });
    if !r.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("Successfully paired")) {
        return no("The phone didn't take it. Its code changes each time: look again, and keep that page open on the phone.");
    }
    // where it's reached now it's paired: the phone says so on the network by itself, when this adb can hear it
    for _ in 0..4 {
        let l = output(t.adb().args(["mdns", "services"])).unwrap_or_default();
        let found = l.lines().filter(|l| l.contains("_adb-tls-connect")).filter_map(|l| address(l.split_whitespace().last()?)).find(|x| x.ip() == a.ip());
        if let Some(x) = found {
            return reach(&t, x);
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    json!({ "ok": true, "paired": true, "connected": false })
}
fn reach(t: &Tools, a: SocketAddrV4) -> Value {
    let said = output(t.adb().args(["connect", &a.to_string()])).unwrap_or_default();
    if said.contains("connected to") { json!({ "ok": true, "paired": true, "connected": true }) } else { no("The phone didn't answer. Is Wireless debugging still on, and the phone on the same Wi-Fi?") }
}
pub fn connect(v: &Value) -> Value {
    let Some(t) = find() else { return no(NOT_HERE) };
    match address(&text(v, "address")) {
        Some(a) => reach(&t, a),
        None => no("Write the address as the phone shows it, like 192.168.1.20:41555."),
    }
}
/// The panel closed: adb's server (this one's own) ends too.
pub fn done() -> Value {
    if let Some(t) = find() {
        if TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, 5038)), Duration::from_millis(200)).is_ok() {
            let _ = output(t.adb().arg("kill-server"));
        }
    }
    json!({ "ok": true })
}

fn serial_ok(s: &str) -> bool {
    !s.is_empty() && s.len() < 128 && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || ":._-()".contains(c))
}

// ------------------------------------------------------------------ the picture in the panel

/// Where scrcpy's small program sits on the phone while its screen shows; taken away after.
const FAR: &str = "/data/local/tmp/hearth-scrcpy-server.jar";

struct Stream {
    server: Child,
    port: u16,
}
fn scid() -> u32 {
    let mut b = [0u8; 4];
    let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b));
    u32::from_be_bytes(b) & 0x7fff_ffff
}
fn start(t: &Tools, serial: &str) -> Result<(Stream, TcpStream, TcpStream), &'static str> {
    let gone = "The phone isn't connected any more.";
    output(t.on(serial).arg("push").arg(&t.server).arg(FAR)).ok_or(gone)?;
    let id = scid();
    let port: u16 = output(t.on(serial).args(["forward", "tcp:0", &format!("localabstract:scrcpy_{id:08x}")])).and_then(|p| p.trim().parse().ok()).ok_or(gone)?;
    let far = format!(
        "CLASSPATH={FAR} app_process / com.genymobile.scrcpy.Server {} scid={id:08x} log_level=warn audio=false control=true tunnel_forward=true max_size=1024 max_fps={FPS} video_bit_rate=3000000 raw_stream=true send_dummy_byte=true",
        t.version
    );
    let server = t.on(serial).args(["shell", &far]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| gone)?;
    let mut s = Stream { server, port };
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    // adb takes the connection before the phone's program listens: only the byte it sends first says it's really there
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        if let Ok(mut video) = TcpStream::connect_timeout(&at, Duration::from_secs(2)) {
            let _ = video.set_read_timeout(Some(Duration::from_secs(5)));
            let mut b = [0u8; 1];
            if video.read_exact(&mut b).is_ok() {
                let _ = video.set_read_timeout(None);
                if let Ok(control) = TcpStream::connect_timeout(&at, Duration::from_secs(2)) {
                    let _ = control.set_nodelay(true);
                    return Ok((s, video, control));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let _ = s.server.kill();
    let _ = s.server.wait();
    tidy(t, serial, port);
    Err("The phone didn't start sending its screen. Unlock it and try again.")
}

fn tidy(t: &Tools, serial: &str, port: u16) {
    let _ = output(t.on(serial).args(["shell", "rm", "-f", FAR]));
    let _ = output(t.on(serial).args(["forward", "--remove", &format!("tcp:{port}")]));
}

/// Lines out: {frame, w, h} for each new picture. Lines in: {t: "down" | "move" | "up", x, y} (0 to 1), {wheel, x, y},
/// {text}, {key}. Ends when standard input closes or the phone goes.
pub fn screen(serial: &str) -> Value {
    let Some(t) = find() else { return no(NOT_HERE) };
    if !serial_ok(serial) {
        return no("Pick a phone first.");
    }
    let Some(ffmpeg) = which("ffmpeg") else { return no("Showing the screen here needs ffmpeg, and this PC doesn't have it.") };
    let (mut s, video, control) = match start(&t, serial) {
        Ok(x) => x,
        Err(e) => return no(e),
    };
    let ff = tied(ffmpeg)
        .args(["-loglevel", "quiet", "-probesize", "32", "-analyzeduration", "0", "-fflags", "nobuffer", "-flags", "low_delay", "-f", "h264", "-i", "pipe:0", "-an", "-fps_mode", "passthrough", "-c:v", "mjpeg", "-q:v", "4", "-f", "image2pipe", "pipe:1"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let base = run_dir().join(format!("phone-{}", std::process::id()));
    let files: Vec<PathBuf> = (0..3).map(|n| base.with_extension(format!("{n}.jpg"))).collect();
    let mut why = "";
    if let Ok(mut ff) = ff {
        let size = Arc::new(AtomicU32::new(0));
        let (into, from) = (ff.stdin.take(), ff.stdout.take());
        let shut = video.try_clone();
        let feed = std::thread::spawn(move || {
            let (mut v, Some(mut i)) = (video, into) else { return };
            let _ = std::io::copy(&mut v, &mut i);
        });
        // what the phone says back (its clipboard) isn't asked for: read, so it never waits on us, and let go
        if let Ok(mut c) = control.try_clone() {
            std::thread::spawn(move || drop(std::io::copy(&mut c, &mut std::io::sink())));
        }
        let (sz, f2) = (size.clone(), files.clone());
        let draw = std::thread::spawn(move || if let Some(o) = from { pictures(o, &f2, &sz) });
        let (tx, rx) = std::sync::mpsc::channel();
        let ended = tx.clone();
        std::thread::spawn(move || {
            let mut control = control;
            for l in BufReader::new(std::io::stdin()).lines().map_while(Result::ok) {
                let s = size.load(Ordering::Relaxed);
                let m = serde_json::from_str::<Value>(&l).ok().map(|v| message(&v, (s >> 16) as u16, s as u16)).unwrap_or_default();
                if !m.is_empty() && control.write_all(&m).is_err() {
                    break;
                }
            }
            let _ = tx.send(true);
        });
        std::thread::spawn(move || {
            let _ = draw.join();
            let _ = ended.send(false);
        });
        if rx.recv() == Ok(false) {
            why = "The phone stopped sending its screen.";
        }
        if let Ok(v) = shut {
            let _ = v.shutdown(std::net::Shutdown::Both);
        }
        let _ = ff.kill();
        let _ = ff.wait();
        let _ = feed.join();
    } else {
        why = "ffmpeg couldn't be started.";
    }
    let _ = s.server.kill();
    let _ = s.server.wait();
    tidy(&t, serial, s.port);
    files.iter().for_each(|f| drop(std::fs::remove_file(f)));
    if why.is_empty() { json!({ "ok": true, "ended": true }) } else { no(why) }
}

/// Each whole JPEG out of the stream, into the next of three files (so one being shown is never written).
fn pictures(mut from: impl Read, files: &[PathBuf], size: &AtomicU32) {
    let (mut got, mut buf, mut n) = (Vec::new(), vec![0u8; 65536], 0usize);
    while let Ok(k) = from.read(&mut buf) {
        if k == 0 {
            break;
        }
        got.extend_from_slice(&buf[..k]);
        let mut newest = None;
        while let Some((a, z)) = jpeg(&got) {
            newest = Some(got[a..z].to_vec());
            got.drain(..z);
        }
        if got.len() > 32 << 20 {
            got.clear();
        }
        // several at once: only the newest is worth drawing
        if let Some(j) = newest {
            let f = &files[n % files.len()];
            n += 1;
            if let (Some((w, h)), Ok(())) = (jpeg_size(&j), std::fs::write(f, &j)) {
                size.store((w as u32) << 16 | h as u32, Ordering::Relaxed);
                line(&json!({ "frame": f, "w": w, "h": h, "n": n }));
            }
        }
    }
}
fn jpeg(b: &[u8]) -> Option<(usize, usize)> {
    let a = b.windows(3).position(|w| w == [0xff, 0xd8, 0xff])?;
    let z = b[a..].windows(2).position(|w| w == [0xff, 0xd9])?;
    Some((a, a + z + 2))
}
fn jpeg_size(b: &[u8]) -> Option<(u16, u16)> {
    let mut i = 2;
    while i + 9 < b.len() && b[i] == 0xff {
        if matches!(b[i + 1], 0xc0..=0xc2) {
            let n = |k: usize| u16::from_be_bytes([b[i + k], b[i + k + 1]]);
            return Some((n(7), n(5)));
        }
        i += 2 + u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
    }
    None
}

/// scrcpy 3's control messages (app/src/control_msg.c); empty for what isn't one. w, h: the picture the place is in.
fn message(v: &Value, w: u16, h: u16) -> Vec<u8> {
    let part = |k: &str| v[k].as_f64().filter(|x| (0.0..=1.0).contains(x));
    let place = || {
        let (x, y) = (part("x")?, part("y")?);
        (w > 0 && h > 0).then(|| {
            let mut o = Vec::new();
            o.extend(((x * (w - 1) as f64).round() as i32).to_be_bytes());
            o.extend(((y * (h - 1) as f64).round() as i32).to_be_bytes());
            o.extend(w.to_be_bytes());
            o.extend(h.to_be_bytes());
            o
        })
    };
    let mut o = Vec::new();
    if let Some(t) = v["t"].as_str() {
        let (Some(p), Some(a)) = (place(), ["down", "up", "move"].iter().position(|x| *x == t)) else { return o };
        let press: u16 = if a == 1 { 0 } else { 0xffff };
        o.extend([2, a as u8]);
        o.extend((-2i64).to_be_bytes());                             // one finger
        o.extend(p);
        o.extend(press.to_be_bytes());
        o.extend(0u32.to_be_bytes());
        o.extend(0u32.to_be_bytes());
    } else if let Some(n) = v["wheel"].as_f64() {
        let Some(p) = place() else { return o };
        o.push(3);
        o.extend(p);
        o.extend(0i16.to_be_bytes());
        o.extend((((n / 16.0).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_be_bytes());
        o.extend(0u32.to_be_bytes());
    } else if let Some(t) = v["text"].as_str() {
        // 300 bytes at a time is the most it takes
        let mut part = String::new();
        for c in t.chars().filter(|c| !c.is_control()).take(2000).map(Some).chain([None]) {
            if c.is_none_or(|c| part.len() + c.len_utf8() > 300) && !part.is_empty() {
                o.push(1);
                o.extend((part.len() as u32).to_be_bytes());
                o.extend(part.as_bytes());
                part.clear();
            }
            part.extend(c);
        }
    } else if let Some(k) = v["key"].as_str().and_then(|k| KEYS.iter().find(|x| x.0 == k)) {
        for a in [0u8, 1] {
            o.extend([0, a]);
            o.extend(k.1.to_be_bytes());
            o.extend(0u32.to_be_bytes());
            o.extend(0u32.to_be_bytes());
        }
    }
    o
}
/// Android's own numbers for its keys.
const KEYS: &[(&str, u32)] = &[("home", 3), ("back", 4), ("up", 19), ("down", 20), ("left", 21), ("right", 22), ("tab", 61), ("enter", 66), ("backspace", 67), ("delete", 112), ("apps", 187)];

// ------------------------------------------------------------------ its sound, its mic, and the screen in a window

/// Waits for whichever ends first: the program, or standard input.
fn until_closed(mut c: Child, sorry: &str) -> Value {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        let _ = tx.send(());
    });
    loop {
        if rx.recv_timeout(Duration::from_millis(400)).is_ok() {
            let _ = c.kill();
            let _ = c.wait();
            return json!({ "ok": true, "ended": true });
        }
        if let Ok(Some(_)) = c.try_wait() {
            return no(sorry);
        }
    }
}
fn pactl(a: &[&str]) -> Option<String> {
    output(tied("pactl").args(a)).map(|t| t.trim().to_string())
}
/// Its sound plays on this PC; or its mic becomes a microphone here ("Phone") that any app can pick, and is gone after.
pub fn sound(serial: &str, mic: bool) -> Value {
    let Some(t) = find() else { return no(NOT_HERE) };
    if !serial_ok(serial) {
        return no("Pick a phone first.");
    }
    let mut c = t.scrcpy(serial);
    c.args(["--no-video", "--no-window", "--no-control", "--require-audio", if mic { "--audio-source=mic" } else { "--audio-source=output" }]).stdout(Stdio::null()).stderr(Stdio::null());
    let mut mods = Vec::new();
    if mic {
        let a = pactl(&["load-module", "module-null-sink", "sink_name=hearth_phone_in", "sink_properties=device.description=Phone-in"]);
        let b = a.as_ref().and_then(|_| pactl(&["load-module", "module-remap-source", "master=hearth_phone_in.monitor", "source_name=hearth_phone_mic", "source_properties=device.description=Phone"]));
        let ok = b.is_some();
        mods.extend(b.into_iter().chain(a));
        if !ok {
            mods.iter().for_each(|m| drop(pactl(&["unload-module", m])));
            return no("A microphone couldn't be made for it on this PC.");
        }
        c.env("PULSE_SINK", "hearth_phone_in").env("SDL_AUDIODRIVER", "pulseaudio");
    }
    let r = match c.spawn() {
        Ok(c) => {
            line(&json!({ "on": true }));
            until_closed(c, "The phone didn't send any sound. It needs Android 11 or newer, and to be unlocked when it starts.")
        }
        Err(_) => no("scrcpy couldn't be started."),
    };
    mods.iter().for_each(|m| drop(pactl(&["unload-module", m])));
    r
}
/// Bigger: scrcpy's own window, until it's closed.
pub fn big(serial: &str, title: &str) -> Value {
    let Some(t) = find() else { return no(NOT_HERE) };
    if !serial_ok(serial) {
        return no("Pick a phone first.");
    }
    let title: String = title.chars().filter(|c| !c.is_control()).take(60).collect();
    let r = t.scrcpy(serial).arg("--no-audio").arg(format!("--window-title={}", if title.is_empty() { "Phone" } else { &title })).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if r.is_ok_and(|s| s.success()) { json!({ "ok": true }) } else { no("The phone's window closed by itself. Is the phone still connected?") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_sent_to_the_phone() {
        let m = message(&json!({"t": "down", "x": 1.0, "y": 0.5}), 101, 201);
        assert_eq!(m.len(), 32);
        assert_eq!(m, [&[2u8, 0][..], &(-2i64).to_be_bytes(), &100i32.to_be_bytes(), &100i32.to_be_bytes(), &101u16.to_be_bytes(), &201u16.to_be_bytes(), &[0xff, 0xff], &[0; 8]].concat());
        assert_eq!(message(&json!({"wheel": -1.0, "x": 0.0, "y": 0.0}), 10, 10).len(), 21);
        assert_eq!(message(&json!({"key": "back"}), 0, 0).len(), 28);
        assert_eq!(message(&json!({"text": "hé"}), 0, 0), [1, 0, 0, 0, 3, b'h', 0xc3, 0xa9]);
        assert_eq!(message(&json!({"text": "x".repeat(301)}), 0, 0).len(), 5 + 300 + 5 + 1);
        for bad in [json!({"t": "down", "x": 1.2, "y": 0.0}), json!({"t": "jump", "x": 0.0, "y": 0.0}), json!({"key": "power"}), json!({})] {
            assert!(message(&bad, 10, 10).is_empty(), "{bad}");
        }
        assert!(message(&json!({"t": "down", "x": 0.0, "y": 0.0}), 0, 0).is_empty(), "no picture yet: nowhere to press");
    }
    #[test]
    fn pictures_come_out_whole() {
        let j = |w: u16| [&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 11, 8, 0, 9][..], &w.to_be_bytes(), &[1, 1, 0x11, 0, 5, 5, 0xff, 0xd9]].concat();
        let d = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = (0..3).map(|n| d.path().join(format!("{n}.jpg"))).collect();
        let size = AtomicU32::new(0);
        pictures(&[j(7), j(8)].concat()[..], &files, &size);
        assert_eq!(size.load(Ordering::Relaxed), 8 << 16 | 9);
        assert_eq!(std::fs::read(&files[0]).unwrap(), j(8), "only the newest of two at once");
    }
    #[test]
    fn phones_and_addresses() {
        let l = "* daemon started successfully\nList of devices attached\n1A2B device usb:1-2 product:husky model:Pixel_8_Pro device:husky transport_id:1\n192.168.1.20:41555 unauthorized transport_id:2\n\n";
        let p = phones(l);
        assert_eq!((p.len(), &p[0]["name"], &p[1]["state"], &p[1]["wifi"]), (2, &json!("Pixel 8 Pro"), &json!("unauthorized"), &json!(true)));
        assert!(address("192.168.1.20:37123").is_some());
        for bad in ["8.8.8.8:5555", "192.168.1.20", "phone:1", "192.168.1.20:0", "-s"] {
            assert!(address(bad).is_none(), "{bad}");
        }
        assert!(serial_ok("192.168.1.20:41555") && serial_ok("adb-1A2B-x (2)._adb-tls-connect._tcp".replace(' ', "").as_str()));
        assert!(!serial_ok("--help") && !serial_ok("a;b") && !serial_ok(""));
    }
}
