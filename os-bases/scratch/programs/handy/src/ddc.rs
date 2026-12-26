//! `ddcutil`: a screen's own settings over its cable (DDC/CI on the graphics card's I2C bus): is it there (detect), its brightness
//! (feature 10) and its power (D6). Feature numbers are hexadecimal, values decimal, as in ddcutil. Devices are the ones the
//! person at the PC may open (../../devices: 60-hearth-programs.rules lets them have only graphics cards' buses).

use crate::{names, option, read, Bad, R};
use std::os::fd::AsRawFd;
use std::time::Duration;

const DDC: u16 = 0x37;
const EDID: u16 = 0x50;

/// A bus a screen may be on: what's written to it, what's read back.
pub trait Bus {
    fn write(&mut self, to: u16, b: &[u8]) -> Result<(), String>;
    fn read(&mut self, from: u16, n: usize) -> Result<Vec<u8>, String>;
    fn wait(&self, _ms: u64) {}
}

struct Real(std::fs::File);
#[repr(C)]
struct Message {
    addr: u16,
    flags: u16,
    len: u16,
    buf: *mut u8,
}
#[repr(C)]
struct Messages {
    list: *mut Message,
    n: u32,
}
impl Real {
    fn open(bus: u32) -> Result<Real, String> {
        std::fs::File::options().read(true).write(true).open(format!("/dev/i2c-{bus}")).map(Real).map_err(|e| format!("/dev/i2c-{bus}: {e}"))
    }
    fn send(&self, addr: u16, flags: u16, b: &mut [u8]) -> Result<(), String> {
        let mut m = Message { addr, flags, len: b.len() as u16, buf: b.as_mut_ptr() };
        let mut all = Messages { list: &mut m, n: 1 };
        // I2C_RDWR
        if unsafe { libc::ioctl(self.0.as_raw_fd(), 0x0707, &mut all) } < 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }
}
impl Bus for Real {
    fn write(&mut self, to: u16, b: &[u8]) -> Result<(), String> {
        self.send(to, 0, &mut b.to_vec())
    }
    fn read(&mut self, from: u16, n: usize) -> Result<Vec<u8>, String> {
        let mut b = vec![0; n];
        self.send(from, 1, &mut b)?;
        Ok(b)
    }
    fn wait(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// A message to the screen: from us (0x51), its length, its words, and a sum that starts with the screen's address.
fn message(words: &[u8]) -> Vec<u8> {
    let mut m = vec![0x51, 0x80 | words.len() as u8];
    m.extend(words);
    m.push(m.iter().fold(0x6E, |a, b| a ^ b));
    m
}

/// A feature's value now and the most it can be. Screens are slow and miss messages: asked up to five times, waiting longer.
pub fn get(bus: &mut dyn Bus, feature: u8) -> Result<(u16, u16), String> {
    let mut why = String::new();
    for n in 0..5 {
        let go = |bus: &mut dyn Bus| -> Result<(u16, u16), String> {
            bus.write(DDC, &message(&[0x01, feature]))?;
            bus.wait(50 + 30 * n);
            let b = bus.read(DDC, 11)?;
            if b[0] != 0x6E || b[1] != 0x88 || b[2] != 0x02 || b[4] != feature {
                return Err("the screen gave no answer that makes sense".into());
            }
            if b[..10].iter().fold(0x50, |a, x| a ^ x) != b[10] {
                return Err("the screen's answer came damaged".into());
            }
            if b[3] != 0 {
                return Err(format!("Unsupported feature code {feature:02x}"));
            }
            Ok((u16::from_be_bytes([b[8], b[9]]), u16::from_be_bytes([b[6], b[7]])))
        };
        match go(bus) {
            Ok(v) => return Ok(v),
            Err(e) if e.starts_with("Unsupported") => return Err(e),
            Err(e) => why = e,
        }
        bus.wait(40 + 40 * n);
    }
    Err(why)
}

pub fn set(bus: &mut dyn Bus, feature: u8, value: u16) -> Result<(), String> {
    let v = value.to_be_bytes();
    let mut r = Ok(());
    for n in 0..4 {
        r = bus.write(DDC, &message(&[0x03, feature, v[0], v[1]]));
        bus.wait(60 + 40 * n);
        if r.is_ok() {
            break;
        }
    }
    r
}

/// The number at the end of i2c-7.
fn bus_number(n: &str) -> Option<u32> {
    n.strip_prefix("i2c-")?.parse().ok()
}

/// A connector's bus: its own, under it (DisplayPort) or by its `ddc` link; else (Nvidia's own driver says none) the card's bus on
/// which the same screen answers.
fn bus_of(sys: &str, connector: &str, edid: &mut dyn FnMut(u32) -> Vec<u8>) -> Option<u32> {
    let d = format!("{sys}/class/drm/{connector}");
    if let Some(b) = names(&d).iter().find_map(|n| bus_number(n)) {
        return Some(b);
    }
    if let Some(b) = std::fs::canonicalize(format!("{d}/ddc")).ok().and_then(|p| bus_number(&p.file_name()?.to_string_lossy())) {
        return Some(b);
    }
    let want = std::fs::read(format!("{d}/edid")).unwrap_or_default();
    if want.len() < 128 {
        return None;
    }
    names(format!("{sys}/bus/i2c/devices")).iter().filter(|n| read(format!("{sys}/bus/i2c/devices/{n}/name")).starts_with("NVIDIA")).filter_map(|n| bus_number(n)).find(|b| edid(*b).get(..128) == Some(&want[..128]))
}

/// Screens on a cable, plugged in: (connector, bus). A built-in panel isn't one.
fn screens(sys: &str, edid: &mut dyn FnMut(u32) -> Vec<u8>) -> Vec<(String, u32)> {
    names(format!("{sys}/class/drm")).into_iter().filter(|n| n.starts_with("card") && n.contains('-') && !["eDP", "LVDS", "DSI", "Virtual", "Writeback"].iter().any(|k| n.contains(k)))
        .filter(|n| read(format!("{sys}/class/drm/{n}/status")) == "connected").filter_map(|n| bus_of(sys, &n, edid).map(|b| (n, b))).collect()
}

fn real_edid(bus: u32) -> Vec<u8> {
    let go = || -> Result<Vec<u8>, String> {
        let mut b = Real::open(bus)?;
        b.write(EDID, &[0])?;
        b.read(EDID, 128)
    };
    go().unwrap_or_default()
}

fn hex(s: &str) -> Result<u8, Bad> {
    u8::from_str_radix(s.trim_start_matches("0x"), 16).map_err(|_| Bad(1, format!("{s} isn't a feature code")))
}

pub fn command(args: &[String]) -> R {
    let found = || screens("/sys", &mut real_edid);
    let bus = || -> R<Real> {
        let n = match (option(args, &["--bus", "-b"]), option(args, &["--display", "-d"])) {
            (Some(b), _) => b.parse().map_err(|_| "that isn't a bus")?,
            (_, d) => {
                let d: usize = d.unwrap_or("1".into()).parse().map_err(|_| "that isn't a display")?;
                found().get(d.wrapping_sub(1)).ok_or("Display not found")?.1
            }
        };
        Ok(Real::open(n)?)
    };
    // The words that aren't options (or an option's own).
    let mut words = Vec::new();
    let mut skip = false;
    for a in args {
        if skip || a.starts_with('-') {
            skip = !skip && ["--bus", "-b", "--display", "-d"].contains(&a.as_str());
        } else {
            words.push(a.as_str());
        }
    }
    match words[..] {
        ["detect"] => {
            let all = found();
            if all.is_empty() {
                println!("No displays found");
            }
            for (i, (connector, bus)) in all.iter().enumerate() {
                let answers = Real::open(*bus).and_then(|mut b| get(&mut b, 0x10));
                println!("{}\n   I2C bus:          /dev/i2c-{bus}\n   DRM connector:    {connector}", if answers.is_ok() { format!("Display {}", i + 1) } else { "Invalid display".into() });
                if let Err(e) = answers {
                    println!("   DDC communication failed: {e}");
                }
            }
            Ok(())
        }
        ["getvcp", f] => {
            let f = hex(f)?;
            let (now, most) = get(&mut bus()?, f)?;
            println!("VCP {f:02X} C {now} {most}");
            Ok(())
        }
        ["setvcp", f, v] => {
            let v = v.strip_prefix('x').or(v.strip_prefix("0x")).map(|h| u16::from_str_radix(h, 16).ok()).unwrap_or(v.parse().ok()).ok_or("that isn't a value")?;
            Ok(set(&mut bus()?, hex(f)?, v)?)
        }
        _ => Err("ddcutil detect | getvcp FEATURE | setvcp FEATURE VALUE [--bus N | --display N] [--terse]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen that misses the first message, keeps its brightness, and has nothing but that.
    struct Screen {
        missed: u32,
        value: u16,
        answer: Vec<u8>,
    }
    impl Bus for Screen {
        fn write(&mut self, to: u16, b: &[u8]) -> Result<(), String> {
            assert_eq!(to, 0x37);
            assert_eq!(b.iter().fold(0x6E, |a, x| a ^ x), 0, "the sum is right");
            if self.missed > 0 {
                self.missed -= 1;
                return Err("Remote I/O error".into());
            }
            match b[2] {
                1 => {
                    let v = self.value.to_be_bytes();
                    let mut a = vec![0x6E, 0x88, 2, (b[3] != 0x10) as u8, b[3], 0, 0, 80, v[0], v[1]];
                    a.push(a.iter().fold(0x50, |x, y| x ^ y));
                    self.answer = a;
                }
                3 => self.value = u16::from_be_bytes([b[4], b[5]]),
                _ => panic!(),
            }
            Ok(())
        }
        fn read(&mut self, _: u16, n: usize) -> Result<Vec<u8>, String> {
            assert_eq!(n, 11);
            Ok(self.answer.clone())
        }
    }

    #[test]
    fn a_screens_brightness_is_read_and_set() {
        let mut s = Screen { missed: 2, value: 40, answer: vec![0; 11] };
        assert_eq!(get(&mut s, 0x10).unwrap(), (40, 80));
        s.missed = 1;
        set(&mut s, 0x10, 60).unwrap();
        assert_eq!(get(&mut s, 0x10).unwrap(), (60, 80));
        assert!(get(&mut s, 0x12).unwrap_err().contains("Unsupported"));
        s.missed = 99;
        assert!(get(&mut s, 0x10).is_err() && set(&mut s, 0x10, 1).is_err(), "one that never answers is said");
        // The words of the standard's own example: brightness, asked.
        assert_eq!(message(&[0x01, 0x10]), [0x51, 0x82, 0x01, 0x10, 0xAC]);
    }

    #[test]
    fn which_bus_a_screen_is_on() {
        let d = std::env::temp_dir().join(format!("hearth-ddc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let put = |p: &str, t: &[u8]| {
            let p = d.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        put("class/drm/card1-DP-1/status", b"connected\n");
        put("class/drm/card1-DP-1/i2c-7/name", b"AUX");
        put("class/drm/card1-HDMI-A-1/status", b"connected\n");
        put("devices/i2c-3/name", b"AMDGPU");
        std::os::unix::fs::symlink("../../../devices/i2c-3", d.join("class/drm/card1-HDMI-A-1/ddc")).unwrap();
        put("class/drm/card1-DP-2/status", b"disconnected\n");
        put("class/drm/card1-eDP-1/status", b"connected\n");
        put("class/drm/card2-HDMI-A-2/status", b"connected\n");
        put("class/drm/card2-HDMI-A-2/edid", &[7; 256]);
        put("bus/i2c/devices/i2c-9/name", b"NVIDIA i2c adapter 4 at 1:00.0\n");
        put("bus/i2c/devices/i2c-8/name", b"NVIDIA i2c adapter 3 at 1:00.0\n");
        put("bus/i2c/devices/i2c-1/name", b"SMBus\n");
        let mut asked = Vec::new();
        let got = screens(&d.to_string_lossy(), &mut |b| {
            asked.push(b);
            vec![if b == 9 { 7 } else { 1 }; 128]
        });
        assert_eq!(got, [("card1-DP-1".to_string(), 7), ("card1-HDMI-A-1".to_string(), 3), ("card2-HDMI-A-2".to_string(), 9)]);
        assert!(!asked.contains(&1), "the PC's own parts' bus isn't touched");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
