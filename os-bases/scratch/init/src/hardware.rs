//! What a PC should come back with after a restart: the screen's brightness, the keyboard light's, and Bluetooth, Wi-Fi or
//! mobile data turned off (rfkill). Saved when you change them and before turning off or sleeping, put back when the part
//! shows up (what systemd-backlight and systemd-rfkill do elsewhere). One file, /var/lib/hearth/hardware-state.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FIRST: &str = "hearth-hardware 1";
/// The screen is never put back darker than this part of its brightest: a PC must never come back looking off.
const DARKEST: u64 = 20;

pub struct State {
    file: PathBuf,
    sys: PathBuf,
    values: Mutex<BTreeMap<String, String>>,
}

/// A light's saved brightness, "120/255", fitted to what it can do now.
pub fn fitted(saved: &str, max: u64, screen: bool) -> Option<u64> {
    let (v, m) = saved.split_once('/')?;
    let (v, m): (u64, u64) = (v.parse().ok()?, m.parse().ok()?);
    if m == 0 || max == 0 || v > m {
        return None;
    }
    let now = if m == max { v } else { v * max / m };
    Some(if screen { now.max((max / DARKEST).max(1)) } else { now })
}

pub fn kind_name(kind: u8) -> &'static str {
    match kind {
        1 => "wifi",
        2 => "bluetooth",
        3 => "uwb",
        4 => "wimax",
        5 => "mobile",
        6 => "gps",
        7 => "fm",
        8 => "nfc",
        _ => "",
    }
}

impl State {
    pub fn open(file: &Path, sys: &Path) -> State {
        let text = crate::files::read_good(file, &|t| t.starts_with(FIRST)).unwrap_or_default();
        let values = text.lines().skip(1).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        State { file: file.to_path_buf(), sys: sys.to_path_buf(), values: Mutex::new(values) }
    }

    pub fn system() -> State {
        State::open(Path::new("/var/lib/hearth/hardware-state"), Path::new("/sys"))
    }

    /// Changes one thing; the file is only written when that's news.
    pub fn set(&self, key: &str, value: &str) {
        let Ok(mut v) = self.values.lock() else { return };
        if v.get(key).map(String::as_str) == Some(value) {
            return;
        }
        v.insert(key.to_string(), value.to_string());
        let mut text = format!("{FIRST}\n");
        for (k, x) in v.iter() {
            text += &format!("{k}={x}\n");
        }
        if let Err(e) = crate::files::write_whole(&self.file, &text) {
            println!("[hearth-devices] couldn't save the hardware's state: {e}");
        }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.values.lock().ok()?.get(key).cloned()
    }

    /// The lights: every screen's (backlight) and the keyboards'.
    fn lights(&self) -> Vec<(String, PathBuf, bool)> {
        let mut out = Vec::new();
        for (class, screen) in [("backlight", true), ("leds", false)] {
            for e in std::fs::read_dir(self.sys.join("class").join(class)).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if screen || name.contains("kbd_backlight") {
                    out.push((format!("{class}.{name}"), e.path(), screen));
                }
            }
        }
        out
    }

    pub fn save_lights(&self) {
        for (key, dir, _) in self.lights() {
            if let (Some(v), Some(m)) = (number(&dir.join("brightness")), number(&dir.join("max_brightness"))) {
                self.set(&key, &format!("{v}/{m}"));
            }
        }
    }

    /// Puts one light back (or all: `only` empty). Returns what was put back.
    pub fn put_back_lights(&self, only: &str) -> Vec<String> {
        let mut said = Vec::new();
        for (key, dir, screen) in self.lights() {
            if !only.is_empty() && !key.ends_with(&format!(".{only}")) {
                continue;
            }
            let (Some(saved), Some(max)) = (self.get(&key), number(&dir.join("max_brightness"))) else { continue };
            let Some(v) = fitted(&saved, max, screen) else { continue };
            if number(&dir.join("brightness")) != Some(v) && std::fs::write(dir.join("brightness"), v.to_string()).is_ok() {
                said.push(format!("{key} {v}/{max}"));
            }
        }
        said
    }

    /// Follows /dev/rfkill for as long as it's there: puts back what was off when a radio shows up, saves changes.
    pub fn follow_radios(&self) {
        let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/rfkill") else { return };
        let mut b = [0u8; 32];
        while let Ok(n) = f.read(&mut b) {
            if n < 8 {
                break;
            }
            let (idx, kind, op, soft) = (u32::from_ne_bytes([b[0], b[1], b[2], b[3]]), b[4], b[5], b[6]);
            let name = kind_name(kind);
            if name.is_empty() {
                continue;
            }
            let key = format!("off.{name}");
            match op {
                // a radio showed up
                0 => {
                    if let Some(want) = self.get(&key).map(|v| u8::from(v == "yes")).filter(|w| *w != soft) {
                        let mut e = [0u8; 8];
                        e[..4].copy_from_slice(&idx.to_ne_bytes());
                        e[4] = kind;
                        e[5] = 2;
                        e[6] = want;
                        let ok = f.write_all(&e).is_ok();
                        println!("[hearth-devices] {name} turned {} as before{}", if want == 1 { "off" } else { "on" }, if ok { "" } else { ": it didn't take" });
                    }
                }
                // you (or an app) turned one on or off
                2 | 3 => self.set(&key, if soft != 0 { "yes" } else { "no" }),
                _ => {}
            }
        }
    }
}

fn number(p: &Path) -> Option<u64> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_never_comes_back_dark() {
        assert_eq!(fitted("0/19200", 19200, true), Some(960));
        assert_eq!(fitted("0/3", 3, false), Some(0));
        assert_eq!(fitted("100/200", 19200, true), Some(9600));
        assert_eq!(fitted("9999/200", 19200, true), None);
        assert_eq!(fitted("rubbish", 10, true), None);
    }

    #[test]
    fn brightness_is_saved_and_put_back() {
        let d = std::env::temp_dir().join(format!("hearth-hw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let l = d.join("sys/class/backlight/intel_backlight");
        std::fs::create_dir_all(&l).unwrap();
        std::fs::write(l.join("max_brightness"), "19200\n").unwrap();
        std::fs::write(l.join("brightness"), "4000\n").unwrap();
        let file = d.join("state");
        State::open(&file, &d.join("sys")).save_lights();
        std::fs::write(l.join("brightness"), "19200\n").unwrap();
        // a new start: read from the file
        let s = State::open(&file, &d.join("sys"));
        assert_eq!(s.put_back_lights(""), ["backlight.intel_backlight 4000/19200"]);
        assert_eq!(std::fs::read_to_string(l.join("brightness")).unwrap(), "4000");
        s.set("off.bluetooth", "yes");
        // a file cut short by a power cut: the copy before it is used, never an empty one saved over it
        std::fs::write(&file, "").unwrap();
        assert_eq!(State::open(&file, &d.join("sys")).get("backlight.intel_backlight").as_deref(), Some("4000/19200"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
