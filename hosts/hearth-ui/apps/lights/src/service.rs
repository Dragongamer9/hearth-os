//! hearth-lightsd: the only program that may talk to this PC's lights. The Lights window, Settings and the effects ask it, in the words of
//! OpenRGB's SDK (OpenRGB, GPL-2.0-or-later: gitlab.com/CalcProgrammer1/OpenRGB, Documentation/OpenRGBSDK.md), so what was made for that works here.
//!
//! What it knows so far are the lights the kernel itself has a driver for (/sys/class/leds): a keyboard's backlight, a gaming keyboard, the rings of a
//! handheld. A light is a level or a colour there and nothing else can be written, so nothing can be broken by it. Lights that mean something
//! (Caps Lock, the power, a muted microphone, whose controller this is) are never touched. Brands that only answer over USB come one at a time.
//!
//! It listens on this PC only (127.0.0.1), sleeps until it's asked, and leaves the lights as they are when it ends.
//!
//!   hearth-lightsd          runs ($HEARTH_OPENRGB: another address; $HEARTH_LEDS: another folder of lights, for tests)
//!   hearth-lightsd list     says which lights it found, and changes nothing

#[allow(dead_code)]
mod orgb;

use orgb::{kind, Device, Mode, Rgb, Zone, F_PER_LED};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc, Condvar, Mutex};
use std::time::Duration;

/// A light is written at most this often: some are behind a slow chip that does other things too.
const PACE: Duration = Duration::from_millis(80);
const MOST_CLIENTS: usize = 16;
const MOST_BYTES: usize = 1 << 16;

/// What the kernel takes as a colour.
#[derive(Debug, Clone, PartialEq)]
enum Form {
    /// only bright or dark
    Level,
    /// red, green and blue on their own, in this order of places
    Parts([usize; 3], usize),
    /// this many lights, each one number with all three in it
    Whole(usize),
}

#[derive(Debug, Clone)]
struct Light {
    at: PathBuf,
    name: String,
    kind: i32,
    form: Form,
    top: u32,
    /// What's on it, and what it should be.
    shown: Vec<Rgb>,
    wanted: Vec<Rgb>,
}

fn said(p: PathBuf) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

impl Light {
    /// One the kernel has, when it's a light to look at.
    fn look(at: &Path) -> Option<Light> {
        let id = at.file_name()?.to_string_lossy().to_lowercase();
        let place = id.rsplit(':').next()?;
        let (kind, name) = if place.starts_with("kbd_backlight") || place == "kbd_zoned_backlight" {
            (kind::KEYBOARD, if id.starts_with("g15") || id.starts_with("g510") || id.starts_with("g710") { "Gaming keyboard" } else { "Keyboard" })
        } else if place.starts_with("joystick_rings") {
            (kind::GAMEPAD, "Rings around the sticks")
        } else {
            return None;
        };
        let top: u32 = said(at.join("max_brightness")).parse().ok().filter(|n| *n > 0)?;
        let parts: Vec<String> = said(at.join("multi_index")).split_whitespace().map(str::to_string).collect();
        let place_of = |w: &str| parts.iter().position(|p| p == w);
        let form = if parts.is_empty() {
            Form::Level
        } else if parts.iter().all(|p| p == "rgb") {
            Form::Whole(parts.len())
        } else {
            Form::Parts([place_of("red")?, place_of("green")?, place_of("blue")?], parts.len())
        };
        let mut l = Light { at: at.to_path_buf(), name: name.into(), kind, form, top, shown: vec![], wanted: vec![] };
        l.shown = l.now();
        l.wanted = l.shown.clone();
        Some(l)
    }

    fn now(&self) -> Vec<Rgb> {
        let level: u32 = said(self.at.join("brightness")).parse().unwrap_or(0);
        let each: Vec<u32> = said(self.at.join("multi_intensity")).split_whitespace().map(|n| n.parse().unwrap_or(0)).collect();
        let dim = |v: u32| (v.min(255) * level.min(self.top) / self.top) as u8;
        match &self.form {
            Form::Level => vec![[dim(255); 3]],
            Form::Parts(p, _) => vec![p.map(|i| dim(each.get(i).copied().unwrap_or(0)))],
            Form::Whole(n) => (0..*n).map(|i| each.get(i).copied().unwrap_or(0)).map(|v| [v >> 16 & 255, v >> 8 & 255, v & 255].map(dim)).collect(),
        }
    }

    /// The two things to write: the colour (when it has one) and how bright.
    fn words(&self, c: &[Rgb]) -> (Option<String>, u32) {
        let dark = c.iter().all(|c| *c == [0, 0, 0]);
        let on = if dark { 0 } else { self.top };
        match &self.form {
            Form::Level => {
                let most = c.iter().flatten().copied().max().unwrap_or(0) as u32;
                (None, (most * self.top + 127) / 255)
            }
            // (dark is only said with the brightness: the colour stays for when it's lit again)
            _ if dark => (None, 0),
            Form::Parts(p, n) => {
                let mut v = vec![0u32; *n];
                for (at, x) in p.iter().zip(c.first().copied().unwrap_or_default()) {
                    v[*at] = x as u32;
                }
                (Some(v.iter().map(u32::to_string).collect::<Vec<_>>().join(" ")), on)
            }
            Form::Whole(n) => ((0..*n).map(|i| c.get(i).copied().unwrap_or_default()).map(|[r, g, b]| ((r as u32) << 16 | (g as u32) << 8 | b as u32).to_string()).collect::<Vec<_>>().join(" ").into(), on),
        }
    }

    fn put(&mut self) -> std::io::Result<()> {
        let to = self.wanted.clone();
        let (colour, level) = self.words(&to);
        // (not tried again until something else is asked for)
        self.shown = to;
        if let Some(c) = colour {
            std::fs::write(self.at.join("multi_intensity"), c)?;
        }
        std::fs::write(self.at.join("brightness"), level.to_string())
    }

    fn device(&self, index: u32) -> Device {
        let n = self.wanted.len() as u32;
        let direct = Mode { name: "Direct".into(), flags: F_PER_LED, color_mode: 1, ..Default::default() };
        Device {
            index,
            kind: self.kind,
            name: self.name.clone(),
            vendor: "Linux".into(),
            location: self.at.to_string_lossy().into_owned(),
            modes: vec![direct],
            active: 0,
            zones: vec![Zone { name: self.name.clone(), kind: if n > 1 { 1 } else { 0 }, leds: n, rows: 0, cols: 0 }],
            leds: (1..=n).map(|i| format!("Light {i}")).collect(),
            colors: self.wanted.clone(),
        }
    }
}

fn folder() -> PathBuf {
    std::env::var_os("HEARTH_LEDS").map_or_else(|| "/sys/class/leds".into(), PathBuf::from)
}

fn find(folder: &Path) -> Vec<Light> {
    let mut at: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    at.sort();
    at.iter().filter_map(|p| Light::look(p)).collect()
}

/// A device in OpenRGB's words (REQUEST_CONTROLLER_DATA's answer).
fn device_bytes(d: &Device, ver: u32) -> Vec<u8> {
    use orgb::{mode_blob, put_str, put_u16, put_u32};
    let mut v = vec![0; 4];
    v.extend_from_slice(&d.kind.to_le_bytes());
    put_str(&mut v, &d.name);
    if ver >= 1 {
        put_str(&mut v, &d.vendor);
    }
    for s in ["A light this system knows by itself", "", "", &d.location] {
        put_str(&mut v, s);
    }
    put_u16(&mut v, d.modes.len() as u16);
    v.extend_from_slice(&d.active.to_le_bytes());
    for m in &d.modes {
        v.extend_from_slice(&mode_blob(m, ver));
    }
    put_u16(&mut v, d.zones.len() as u16);
    for z in &d.zones {
        put_str(&mut v, &z.name);
        v.extend_from_slice(&z.kind.to_le_bytes());
        for _ in 0..3 {
            put_u32(&mut v, z.leds);
        }
        put_u16(&mut v, 0);
    }
    put_u16(&mut v, d.leds.len() as u16);
    for l in &d.leds {
        put_str(&mut v, l);
        put_u32(&mut v, 0);
    }
    put_u16(&mut v, d.colors.len() as u16);
    for c in &d.colors {
        v.extend_from_slice(&[c[0], c[1], c[2], 0]);
    }
    let size = v.len() as u32;
    v[..4].copy_from_slice(&size.to_le_bytes());
    v
}

/// The colours in what was sent: a count, then four bytes each. A count that says more than is there gives what's there.
fn colours(d: &[u8], at: usize) -> Vec<Rgb> {
    let Some(n) = d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize) else { return vec![] };
    d[at + 2..].chunks_exact(4).take(n).map(|c| [c[0], c[1], c[2]]).collect()
}

#[derive(Default)]
struct Lights {
    all: Mutex<Vec<Light>>,
    asked: Condvar,
}

impl Lights {
    fn want(&self, i: u32, zone: Option<u32>, c: Vec<Rgb>) {
        let mut all = self.all.lock().unwrap_or_else(|e| e.into_inner());
        // (each of them has one zone)
        if zone.is_some_and(|z| z != 0) {
            return;
        }
        if let Some(l) = all.get_mut(i as usize) {
            for (to, c) in l.wanted.iter_mut().zip(c) {
                *to = c;
            }
            if l.wanted != l.shown {
                self.asked.notify_one();
            }
        }
    }

    /// Writes what was asked for, never more often than the lights like; only the newest counts.
    fn keep_writing(&self) {
        loop {
            let mut all = self.all.lock().unwrap_or_else(|e| e.into_inner());
            while all.iter().all(|l| l.wanted == l.shown) {
                all = self.asked.wait(all).unwrap_or_else(|e| e.into_inner());
            }
            for l in all.iter_mut().filter(|l| l.wanted != l.shown) {
                if let Err(e) = l.put() {
                    eprintln!("{} ({}) didn't take it: {e}", l.name, l.at.display());
                }
            }
            drop(all);
            std::thread::sleep(PACE);
        }
    }

    fn rescan(&self, folder: &Path) {
        let new = find(folder);
        let mut all = self.all.lock().unwrap_or_else(|e| e.into_inner());
        let was: Vec<&PathBuf> = all.iter().map(|l| &l.at).collect();
        if was != new.iter().map(|l| &l.at).collect::<Vec<_>>() {
            eprintln!("{}", list(&new));
            *all = new;
        }
    }

    fn answer(&self, s: &mut TcpStream, folder: &Path) -> std::io::Result<()> {
        let mut ver = 0;
        loop {
            let mut h = [0u8; 16];
            s.read_exact(&mut h)?;
            let word = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
            let (dev, id, len) = (word(4), word(8), word(12) as usize);
            if &h[..4] != b"ORGB" || len > MOST_BYTES {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            let mut d = vec![0; len];
            s.read_exact(&mut d)?;
            let first = d.get(..4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            let back = match id {
                orgb::VERSION => {
                    ver = first.min(3);
                    Some(3u32.to_le_bytes().to_vec())
                }
                // (asked when a window opens: what was plugged in since is found then)
                orgb::COUNT => {
                    self.rescan(folder);
                    Some((self.all.lock().unwrap_or_else(|e| e.into_inner()).len() as u32).to_le_bytes().to_vec())
                }
                orgb::DATA => {
                    let l = self.all.lock().unwrap_or_else(|e| e.into_inner()).get(dev as usize).map(|l| l.device(dev));
                    // (one that isn't there any more: the line ends, so nobody waits for an answer)
                    Some(device_bytes(&l.ok_or(std::io::ErrorKind::NotFound)?, if len >= 4 { ver.min(first) } else { 0 }))
                }
                orgb::UPDATE_LEDS => {
                    self.want(dev, None, colours(&d, 4));
                    None
                }
                orgb::UPDATE_ZONE_LEDS => {
                    let zone = d.get(4..8).map_or(u32::MAX, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                    self.want(dev, Some(zone), colours(&d, 8));
                    None
                }
                // (its name, its one mode, looking again: nothing to do)
                _ => None,
            };
            if let Some(b) = back {
                let mut out = b"ORGB".to_vec();
                for x in [dev, id, b.len() as u32] {
                    out.extend_from_slice(&x.to_le_bytes());
                }
                out.extend_from_slice(&b);
                s.write_all(&out)?;
            }
        }
    }
}

fn list(l: &[Light]) -> String {
    if l.is_empty() {
        return "no lights it knows".into();
    }
    l.iter().map(|l| format!("{} ({}), {}", l.name, l.at.display(), match &l.form { Form::Level => "bright or dark".into(), Form::Parts(..) => "any colour".into(), Form::Whole(n) => format!("{n} lights, any colour") })).collect::<Vec<_>>().join("\n")
}

fn serve(on: TcpListener, folder: PathBuf) {
    let lights = Arc::new(Lights::default());
    lights.rescan(&folder);
    let l = lights.clone();
    std::thread::spawn(move || l.keep_writing());
    let here = Arc::new(AtomicUsize::new(0));
    for s in on.incoming() {
        let Ok(mut s) = s else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        if here.load(Ordering::Relaxed) >= MOST_CLIENTS {
            continue;
        }
        here.fetch_add(1, Ordering::Relaxed);
        s.set_nodelay(true).ok();
        s.set_write_timeout(Some(Duration::from_secs(2))).ok();
        let (lights, folder, here) = (lights.clone(), folder.clone(), here.clone());
        std::thread::spawn(move || {
            let _ = lights.answer(&mut s, &folder);
            here.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("list") => return println!("{}", list(&find(&folder()))),
        Some(_) => {
            eprintln!("hearth-lightsd [list]");
            std::process::exit(2);
        }
    }
    let at = orgb::addr();
    if !at.ip().is_loopback() {
        eprintln!("only on this PC: {at} isn't");
        std::process::exit(2);
    }
    match TcpListener::bind(at) {
        Ok(on) => serve(on, folder()),
        Err(e) => {
            eprintln!("{at}: {e} (is OpenRGB running?)");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leds(name: &str, each: &[(&str, &[(&str, &str)])]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lightsd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (led, files) in each {
            std::fs::create_dir_all(d.join(led)).unwrap();
            for (f, t) in *files {
                std::fs::write(d.join(led).join(f), format!("{t}\n")).unwrap();
            }
        }
        d
    }
    const ALL: &[(&str, &[(&str, &str)])] = &[
        ("g15::kbd_backlight", &[("max_brightness", "255"), ("brightness", "255"), ("multi_index", "red green blue"), ("multi_intensity", "10 20 30")]),
        ("ally:rgb:joystick_rings", &[("max_brightness", "255"), ("brightness", "0"), ("multi_index", "rgb rgb rgb rgb"), ("multi_intensity", "0 0 0 0")]),
        ("platform::kbd_backlight", &[("max_brightness", "2"), ("brightness", "1")]),
        ("input3::capslock", &[("max_brightness", "1"), ("brightness", "1")]),
        ("platform::micmute", &[("max_brightness", "1"), ("brightness", "0")]),
        ("input7:rgb:indicator", &[("max_brightness", "255"), ("brightness", "9"), ("multi_index", "red green blue"), ("multi_intensity", "1 2 3")]),
        ("power::kbd_backlight", &[("max_brightness", "0"), ("brightness", "0")]),
    ];

    fn soon(what: impl Fn() -> bool) -> bool {
        (0..100).any(|_| {
            let ok = what();
            if !ok {
                std::thread::sleep(Duration::from_millis(20));
            }
            ok
        })
    }

    #[test]
    fn only_lights_to_look_at_are_found() {
        let d = leds("found", ALL);
        let l = find(&d);
        assert_eq!(l.iter().map(|l| (l.name.as_str(), l.form.clone())).collect::<Vec<_>>(), [("Rings around the sticks", Form::Whole(4)), ("Gaming keyboard", Form::Parts([0, 1, 2], 3)), ("Keyboard", Form::Level)]);
        assert_eq!(l[1].shown, [[10, 20, 30]]);
        assert_eq!(l[2].shown, [[127; 3]]);
    }

    #[test]
    fn what_was_made_for_openrgb_works_with_it() {
        let d = leds("asked", ALL);
        let on = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = on.local_addr().unwrap();
        let f = d.clone();
        std::thread::spawn(move || serve(on, f));
        let mut c = orgb::Conn::to(at).unwrap();
        assert_eq!(c.ver, 3);
        let all = c.devices().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!((all[0].kind, all[0].leds.len(), all[0].direct()), (kind::GAMEPAD, 4, Some(0)));
        assert_eq!(all[1].colors, [[10, 20, 30]]);
        let now = |led: &str, f: &str| said(d.join(led).join(f));
        c.custom(0).unwrap();
        c.leds(0, &[[255, 0, 0], [0, 255, 0], [0, 0, 255], [1, 2, 3]]).unwrap();
        assert!(soon(|| now("ally:rgb:joystick_rings", "brightness") == "255"));
        assert_eq!(now("ally:rgb:joystick_rings", "multi_intensity"), "16711680 65280 255 66051");
        c.zone_leds(1, 0, &[[200, 100, 50]]).unwrap();
        assert!(soon(|| now("g15::kbd_backlight", "multi_intensity") == "200 100 50"));
        // Dark keeps the colour for later; only a level is as bright as the brightest part.
        c.leds(1, &[[0, 0, 0]]).unwrap();
        assert!(soon(|| now("g15::kbd_backlight", "brightness") == "0"));
        assert_eq!(now("g15::kbd_backlight", "multi_intensity"), "200 100 50");
        c.leds(2, &[[255, 120, 0]]).unwrap();
        assert!(soon(|| now("platform::kbd_backlight", "brightness") == "2"));
        // What means something stays as it was.
        assert_eq!((now("input3::capslock", "brightness").as_str(), now("input7:rgb:indicator", "multi_intensity").as_str()), ("1", "1 2 3"));
        // One that isn't there any more, a zone it doesn't have, more colours than lights: nothing happens to the others.
        c.leds(9, &[[1, 1, 1]]).unwrap();
        c.zone_leds(1, 4, &[[9, 9, 9]]).unwrap();
        c.leds(1, &[[7, 7, 7]; 300]).unwrap();
        assert!(soon(|| now("g15::kbd_backlight", "multi_intensity") == "7 7 7"));
        assert!(c.device(9).is_err());
    }

    #[test]
    fn nonsense_ends_the_line_and_nothing_else() {
        let d = leds("nonsense", ALL);
        let on = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = on.local_addr().unwrap();
        std::thread::spawn(move || serve(on, d));
        for bad in [b"GET / HTTP/1.1\r\n\r\n".to_vec(), [b"ORGB".as_slice(), &[0; 8], &[255; 4]].concat()] {
            let mut s = TcpStream::connect(at).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            s.write_all(&bad).unwrap();
            assert!(matches!(s.read(&mut [0; 8]), Ok(0) | Err(_)));
        }
        assert_eq!(orgb::Conn::to(at).unwrap().count().unwrap(), 3);
        for n in 0..12 {
            colours(&vec![255; n], 4);
        }
    }
}
