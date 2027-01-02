//! XInput: up to four controllers, all of them as an Xbox one: the same buttons in the same places, whoever made it.

use std::sync::{atomic::{AtomicBool, Ordering::*}, Arc, Mutex};

use super::{all, Pad, State};
use crate::com::Guid;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Gamepad { buttons: u16, left: u8, right: u8, lx: i16, ly: i16, rx: i16, ry: i16 }
const NOT_THERE: u32 = 1167;
const EMPTY: u32 = 4306;
static ON: AtomicBool = AtomicBool::new(true);

fn pad(n: u32) -> Option<Arc<Pad>> { all().into_iter().find(|p| p.slot == n as usize) }

pub fn shown(p: &Pad, s: &State) -> Gamepad {
    let axis = |c: u16| p.axes.iter().find(|a| a.code == c);
    let part = |c: u16, of: f64| axis(c).filter(|a| a.most > a.least).map(|a| (s.axes[c as usize].clamp(a.least, a.most) as f64 - a.least as f64) / (a.most as f64 - a.least as f64) * of);
    let stick = |c: u16| part(c, 65535.0).map_or(0, |v| (v.round() as i32 - 32768) as i16);
    // (up is down on Linux)
    let up = |c: u16| if axis(c).is_some() { let v = stick(c); if v == 0 { 0 } else { !v } } else { 0 };
    // Most have the right stick on RX and RY and the triggers on Z and RZ; some have the stick there, and the triggers as gas and brake.
    let pedals = axis(9).is_some() && axis(10).is_some();
    let (rx, ry, lt, rt) = if pedals && axis(3).is_none() { (2, 5, 10, 9) } else if pedals { (3, 4, 10, 9) } else { (3, 4, 2, 5) };
    let trigger = |c: u16, key: u16| part(c, 255.0).map_or(if s.down(key) { 255 } else { 0 }, |v| v.round() as u8);
    // (Sony's and Nintendo's say where a button is; the Xbox ones say what's written on it: for X and Y that's not the same number)
    let places = matches!(p.vendor, 0x054c | 0x057e);
    let (x, y) = if places { (0x134, 0x133) } else { (0x133, 0x134) };
    let hat = |c: u16| if axis(c).is_some() { s.axes[c as usize] } else { 0 };
    let mut b = 0;
    for (on, bit) in [(s.down(0x220) || hat(17) < 0, 1), (s.down(0x221) || hat(17) > 0, 2), (s.down(0x222) || hat(16) < 0, 4), (s.down(0x223) || hat(16) > 0, 8), (s.down(0x13b), 0x10), (s.down(0x13a), 0x20), (s.down(0x13d), 0x40), (s.down(0x13e), 0x80), (s.down(0x136), 0x100), (s.down(0x137), 0x200), (s.down(0x13c), 0x400), (s.down(0x130), 0x1000), (s.down(0x131), 0x2000), (s.down(x), 0x4000), (s.down(y), 0x8000)] { if on { b |= bit; } }
    Gamepad { buttons: b, left: trigger(lt, 0x138), right: trigger(rt, 0x139), lx: stick(0), ly: up(1), rx: stick(rx), ry: up(ry) }
}

/// The state, with the button in the middle only for those who know of it.
fn state(n: u32, guide: bool) -> Result<(u32, Gamepad), u32> {
    if n > 3 { return Err(160) }
    let (p, (s, k)) = pad(n).and_then(|p| { let s = p.now(|_, _, _| {})?; Some((p, s)) }).ok_or(NOT_THERE)?;
    if !ON.load(SeqCst) { return Ok((k, Gamepad::default())) }
    let mut g = shown(&p, &s);
    if !guide { g.buttons &= !0x400; }
    Ok((k, g))
}

#[repr(C)]
pub struct Stroke { key: u16, letter: u16, flags: u16, user: u8, hid: u8 }
/// Everything that counts as a key: its number, and whether it's down.
fn keys(g: &Gamepad) -> Vec<(u16, bool)> {
    let mut v: Vec<(u16, bool)> = [(0x1000, 0x5800), (0x2000, 0x5801), (0x4000, 0x5802), (0x8000, 0x5803), (0x200, 0x5804), (0x100, 0x5805), (1, 0x5810), (2, 0x5811), (4, 0x5812), (8, 0x5813), (0x10, 0x5814), (0x20, 0x5815), (0x40, 0x5816), (0x80, 0x5817)].iter().map(|(b, k)| (*k, g.buttons & b != 0)).collect();
    v.extend([(0x5806, g.left > 30), (0x5807, g.right > 30)]);
    for (base, x, y, dead) in [(0x5820, g.lx, g.ly, 7849), (0x5830, g.rx, g.ry, 8689)] {
        let way = |v: i16| if v as i32 > dead { 1 } else if (v as i32) < -dead { -1 } else { 0 };
        let w = match (way(x), way(y)) { (0, 1) => 0, (0, -1) => 1, (1, 0) => 2, (-1, 0) => 3, (-1, 1) => 4, (1, 1) => 5, (1, -1) => 6, (-1, -1) => 7, _ => 99 };
        v.extend((0..8).map(|i| (base + i, i == w)));
    }
    v
}
static SAID: Mutex<[Vec<u16>; 4]> = Mutex::new([const { Vec::new() }; 4]);

win! {
    fn XInputGetState(n: u32, out: *mut (u32, Gamepad)) -> u32 { if out.is_null() { return 160 } match state(n, false) { Ok((k, g)) => { *(out as *mut u32) = k; *((out as usize + 4) as *mut Gamepad) = g; 0 } Err(e) => e } }
    fn XInputGetStateEx(n: u32, out: *mut (u32, Gamepad)) -> u32 { if out.is_null() { return 160 } match state(n, true) { Ok((k, g)) => { *(out as *mut u32) = k; *((out as usize + 4) as *mut Gamepad) = g; 0 } Err(e) => e } }
    fn XInputSetState(n: u32, v: *const [u16; 2]) -> u32 { if n > 3 || v.is_null() { return 160 } let Some(p) = pad(n) else { return NOT_THERE }; let [a, b] = if ON.load(SeqCst) { *v } else { [0, 0] }; if p.shake(a, b) { 0 } else { NOT_THERE } }
    fn XInputEnable(on: i32) { ON.store(on != 0, SeqCst); if on == 0 { for p in all() { p.shake(0, 0); } } }
    fn XInputGetCapabilities(n: u32, flags: u32, out: *mut u8) -> u32 {
        if n > 3 || out.is_null() || flags & !1 != 0 { return 160 }
        let Some(p) = pad(n) else { return NOT_THERE };
        *out = 1;
        *out.add(1) = 1;
        *(out.add(2) as *mut u16) = p.shakes as u16 | if p.bus == 5 { 2 } else { 0 };
        *(out.add(4) as *mut Gamepad) = Gamepad { buttons: 0xf3ff, left: 255, right: 255, lx: -64, ly: -64, rx: -64, ry: -64 };
        *(out.add(16) as *mut [u16; 2]) = if p.shakes { [255, 255] } else { [0, 0] };
        0
    }
    fn XInputGetCapabilitiesEx(x: u32, n: u32, flags: u32, out: *mut u8) -> u32 {
        let r = XInputGetCapabilities(n, flags, out);
        if r != 0 { return r }
        let Some(p) = pad(n) else { return NOT_THERE };
        *(out.add(20) as *mut [u16; 4]) = [p.vendor, p.product, 0x100, 0];
        *(out.add(28) as *mut u32) = 0;
        0
    }
    fn XInputGetBatteryInformation(n: u32, kind: u8, out: *mut [u8; 2]) -> u32 {
        if n > 3 || out.is_null() { return 160 }
        let Some(p) = pad(n) else { *out = [0, 0]; return NOT_THERE };
        // (the other kind is a headset in the controller: there are none here)
        *out = if kind != 0 { [0, 0] } else { match p.battery() { None => [1, 3], Some(f) => [0xff, match f { 0..=5 => 0, 6..=33 => 1, 34..=70 => 2, _ => 3 }] } };
        0
    }
    fn XInputGetKeystroke(n: u32, flags: u32, out: *mut Stroke) -> u32 {
        if out.is_null() || n > 3 && n != 255 { return 160 }
        let mut there = false;
        for i in if n == 255 { 0..4 } else { n..n + 1 } {
            let Ok((_, g)) = state(i, false) else { continue };
            there = true;
            let mut said = SAID.lock().unwrap();
            let said = &mut said[i as usize];
            for (k, down) in keys(&g) {
                let was = said.contains(&k);
                if was == down { continue }
                if down { said.push(k); } else { said.retain(|x| *x != k); }
                *out = Stroke { key: k, letter: 0, flags: if down { 1 } else { 2 }, user: i as u8, hid: 0 };
                return 0;
            }
        }
        if there { EMPTY } else { NOT_THERE }
    }
    fn XInputGetDSoundAudioDeviceGuids(n: u32, a: *mut Guid, b: *mut Guid) -> u32 { if n > 3 { return 160 } if pad(n).is_none() { return NOT_THERE } (*a, *b) = (Guid::default(), Guid::default()); 0 }
    fn XInputGetAudioDeviceIds(n: u32, a: *mut u16, an: *mut u32, b: *mut u16, bn: *mut u32) -> u32 { if n > 3 { return 160 } if pad(n).is_none() { return NOT_THERE } for p in [an, bn] { if !p.is_null() { *p = 0; } } 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad::Axis;

    fn of(vendor: u16, axes: &[(u16, i32, i32)], events: &[(u16, u16, i32)]) -> Gamepad {
        let axes: Vec<Axis> = axes.iter().map(|a| Axis { code: a.0, least: a.1, most: a.2 }).collect();
        let mut s = State::default();
        for a in &axes { s.axes[a.code as usize] = if a.least < 0 { 0 } else if matches!(a.code, 2 | 5 | 9 | 10) { a.least } else { (a.least + a.most + 1) / 2 }; }
        for e in events { s.take(e.0, e.1, e.2); }
        shown(&Pad::test(vendor, axes), &s)
    }

    /// What real ones said, as evtest writes it down.
    #[test]
    fn controllers_of_every_make_are_xbox_ones() {
        // Xbox 360 pad (xpad): sticks -32768 to 32767, triggers 0 to 255, X is 0x133
        let x = [(0, -32768, 32767), (1, -32768, 32767), (2, 0, 255), (3, -32768, 32767), (4, -32768, 32767), (5, 0, 255), (16, -1, 1), (17, -1, 1)];
        assert_eq!(of(0x45e, &x, &[]), Gamepad::default());
        assert_eq!(of(0x45e, &x, &[(1, 0x133, 1), (3, 1, -32768), (3, 5, 255), (3, 17, -1)]), Gamepad { buttons: 0x4001, right: 255, ly: 32767, ..Gamepad::default() });
        // DualSense (hid-playstation): 0 to 255 everywhere, triangle is 0x133 and sits where Y does
        let d = [(0, 0, 255), (1, 0, 255), (2, 0, 255), (3, 0, 255), (4, 0, 255), (5, 0, 255), (16, -1, 1), (17, -1, 1)];
        let g = of(0x54c, &d, &[(1, 0x133, 1), (3, 0, 255), (3, 4, 0), (3, 2, 128), (1, 0x138, 1)]);
        assert_eq!((g.buttons, g.lx, g.ry, g.left), (0x8000, 32767, 32767, 128));
        // Switch Pro (hid-nintendo): its triggers are only buttons
        let g = of(0x57e, &[(0, -32767, 32767), (1, -32767, 32767), (3, -32767, 32767), (4, -32767, 32767), (16, -1, 1), (17, -1, 1)], &[(1, 0x138, 1), (1, 0x130, 1)]);
        assert_eq!((g.buttons, g.left, g.right), (0x1000, 255, 0));
        // an Xbox one on Bluetooth: the right stick on Z and RZ, the triggers as gas and brake
        let g = of(0x45e, &[(0, 0, 65535), (1, 0, 65535), (2, 0, 65535), (5, 0, 65535), (9, 0, 1023), (10, 0, 1023), (16, -1, 1), (17, -1, 1)], &[(3, 2, 65535), (3, 10, 1023)]);
        assert_eq!((g.rx, g.left, g.right), (32767, 255, 0));
    }

    #[test]
    fn a_push_is_a_key_once() {
        let k = keys(&Gamepad { buttons: 0x1000, lx: 20000, ly: 20000, ..Gamepad::default() });
        assert_eq!(k.iter().filter(|k| k.1).map(|k| k.0).collect::<Vec<_>>(), [0x5800, 0x5825]);
    }
}
