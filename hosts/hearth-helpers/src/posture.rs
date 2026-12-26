//! hearth-posture: tells Firehold's Couch when a real mouse, touchpad or keyboard is used. Only reads.

use crate::common::{evdev::*, json::dumps, monotonic};
use crate::out;
use serde_json::json;
use std::os::fd::AsRawFd;

const USAGE: &str = include_str!("posture.txt");
const THROTTLE: f64 = 1.0;
const BTN_LEFT: u16 = 0x110;
const BTN_JOYSTICK: u16 = 0x120;
const BTN_SOUTH: u16 = 0x130;
const ABS_MT_POSITION_X: u16 = 0x35;
/// Q W E R T Y A S D F Z X
const LETTERS: [u16; 12] = [16, 17, 18, 19, 20, 21, 30, 31, 32, 33, 44, 45];

pub fn stays(a: &[String]) -> bool { a.first().is_some_and(|a| a == "watch") }

/// "mouse", "keys" or None. Controllers and Hearth's own virtual pointer and keyboard are neither.
fn classify(name: &str, keys: &[u16], rel: &[u16], abs: &[u16]) -> Option<&'static str> {
    let n = name.to_lowercase();
    if n.starts_with("hearth ") || n.contains("hearth controller") { return None; }
    if keys.contains(&BTN_SOUTH) || keys.contains(&BTN_JOYSTICK) { return None; }
    if keys.contains(&BTN_LEFT) && (rel.contains(&0) || abs.contains(&0) || abs.contains(&ABS_MT_POSITION_X)) { return Some("mouse"); }
    if LETTERS.iter().filter(|c| keys.contains(c)).count() >= 8 { return Some("keys"); }
    None
}

/// A move, a click, a key going down: someone using it.
fn counts(kind: &str, e: &Event) -> bool {
    (e.kind == EV_KEY && e.value == 1) || (kind == "mouse" && (e.kind == EV_REL || e.kind == EV_ABS))
}

fn open_devices(have: &[(Device, &str)]) -> Vec<(Device, &'static str)> {
    list().into_iter().filter(|p| !have.iter().any(|(d, _)| d.path == *p)).filter_map(|p| {
        let d = Device::open(&p).ok()?;
        let k = classify(&d.name, &d.codes(EV_KEY), &d.codes(EV_REL), &d.codes(EV_ABS))?;
        Some((d, k))
    }).collect()
}

pub fn run(a: &[String]) -> i32 {
    let what = a.first().map(String::as_str).unwrap_or("");
    if what != "watch" && what != "devices" { eprintln!("{}", USAGE.trim()); return 2; }
    let mut devs = open_devices(&[]);
    if what == "devices" {
        out!("{}", dumps(&devs.iter().map(|(d, k)| json!({"name": d.name, "path": d.path.to_string_lossy(), "kind": k})).collect()));
        return 0;
    }
    let (mut mouse, mut keys) = (0.0, 0.0);
    let mut rescan = monotonic() + 10.0;
    loop {
        let fds: Vec<_> = devs.iter().map(|(d, _)| d.as_raw_fd()).collect();
        let ready = wait(&fds, Some(5.0));
        let now = monotonic();
        devs.retain(|(d, k)| {
            if !ready.contains(&d.as_raw_fd()) { return true; }
            let Ok(evs) = d.read() else { return false };
            let last = if *k == "mouse" { &mut mouse } else { &mut keys };
            if evs.iter().any(|e| counts(k, e)) && now - *last >= THROTTLE {
                *last = now;
                out!("{}", dumps(&json!({"t": k})));
            }
            true
        });
        if now >= rescan {   // a mouse or keyboard plugged in later
            rescan = now + 10.0;
            let more = open_devices(&devs);
            devs.extend(more);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_controller_and_hearths_own_devices_never_count() {
        let mouse = ([BTN_LEFT], [0u16, 1], [0u16; 0]);
        assert_eq!(classify("Logitech G Pro", &mouse.0, &mouse.1, &mouse.2), Some("mouse"));
        assert_eq!(classify("Hearth controller pointer", &mouse.0, &mouse.1, &mouse.2), None);
        assert_eq!(classify("DualSense Touchpad", &[BTN_LEFT], &[], &[0, 1]), Some("mouse"));
        assert_eq!(classify("Xbox Wireless Controller", &[BTN_SOUTH, BTN_LEFT], &[0], &[0]), None);
        assert_eq!(classify("Keyboard", &LETTERS, &[], &[]), Some("keys"));
        assert_eq!(classify("Power Button", &[116], &[], &[]), None);
    }
}
