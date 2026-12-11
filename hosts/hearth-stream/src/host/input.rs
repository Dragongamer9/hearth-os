//! The player's controller, mouse and keyboard on this PC: virtual devices through uinput (the same way Steam Input
//! and Hearth's own controller host make theirs). Made when the session starts, gone when it ends.

use hearth_stream::keys;
use hearth_stream::media::pad;
use std::io::Write;
use std::os::fd::AsRawFd;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_Z: u16 = 2;
const ABS_RX: u16 = 3;
const ABS_RY: u16 = 4;
const ABS_RZ: u16 = 5;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;
const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_SELECT: u16 = 0x13a;
const BTN_START: u16 = 0x13b;
const BTN_MODE: u16 = 0x13c;
const BTN_THUMBL: u16 = 0x13d;
const BTN_THUMBR: u16 = 0x13e;

// ioctl numbers from linux/uinput.h (_IOW('U', n, ...)).
const UI_SET_EVBIT: u64 = 0x4004_5564;
const UI_SET_KEYBIT: u64 = 0x4004_5565;
const UI_SET_RELBIT: u64 = 0x4004_5566;
const UI_SET_ABSBIT: u64 = 0x4004_5567;
const UI_DEV_SETUP: u64 = 0x405c_5503;
const UI_ABS_SETUP: u64 = 0x401c_5504;
const UI_DEV_CREATE: u64 = 0x5501;
const UI_DEV_DESTROY: u64 = 0x5502;

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
struct UinputAbsSetup {
    code: u16,
    _pad: u16,
    info: AbsInfo,
}

/// One virtual device.
pub struct Dev {
    f: std::fs::File,
}

impl Dev {
    fn new(name: &str, id: (u16, u16, u16), keys: &[u16], rels: &[u16], abs: &[(u16, i32, i32)]) -> Result<Dev, String> {
        let f = std::fs::OpenOptions::new().write(true).custom_flags_nonblock().open("/dev/uinput").map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                "This PC doesn't let Hearth Stream make a controller, mouse or keyboard (/dev/uinput). Update Hearth OS or ask for help".to_string()
            } else {
                format!("No virtual devices on this PC ({e})")
            }
        })?;
        let fd = f.as_raw_fd();
        let io = |req: u64, arg: libc::c_ulong| -> Result<(), String> {
            if unsafe { libc::ioctl(fd, req as _, arg) } < 0 { Err(format!("uinput: {}", std::io::Error::last_os_error())) } else { Ok(()) }
        };
        if !keys.is_empty() {
            io(UI_SET_EVBIT, EV_KEY as _)?;
            for k in keys {
                io(UI_SET_KEYBIT, *k as _)?;
            }
        }
        if !rels.is_empty() {
            io(UI_SET_EVBIT, EV_REL as _)?;
            for r in rels {
                io(UI_SET_RELBIT, *r as _)?;
            }
        }
        if !abs.is_empty() {
            io(UI_SET_EVBIT, EV_ABS as _)?;
            for (a, lo, hi) in abs {
                io(UI_SET_ABSBIT, *a as _)?;
                let s = UinputAbsSetup { code: *a, _pad: 0, info: AbsInfo { value: 0, minimum: *lo, maximum: *hi, fuzz: 0, flat: 0, resolution: 0 } };
                if unsafe { libc::ioctl(fd, UI_ABS_SETUP as _, &s as *const UinputAbsSetup) } < 0 {
                    return Err(format!("uinput: {}", std::io::Error::last_os_error()));
                }
            }
        }
        let mut n = [0u8; 80];
        for (i, b) in name.bytes().take(79).enumerate() {
            n[i] = b;
        }
        let setup = UinputSetup { id: InputId { bustype: 0x03, vendor: id.0, product: id.1, version: id.2 }, name: n, ff_effects_max: 0 };
        if unsafe { libc::ioctl(fd, UI_DEV_SETUP as _, &setup as *const UinputSetup) } < 0 {
            return Err(format!("uinput: {}", std::io::Error::last_os_error()));
        }
        io(UI_DEV_CREATE, 0)?;
        Ok(Dev { f })
    }

    fn emit(&mut self, evs: &[(u16, u16, i32)]) {
        let mut buf = Vec::with_capacity((evs.len() + 1) * 24);
        for (t, c, v) in evs.iter().copied().chain(std::iter::once((EV_SYN, SYN_REPORT, 0))) {
            buf.extend_from_slice(&[0u8; 16]); // time: the kernel fills it in
            buf.extend_from_slice(&t.to_ne_bytes());
            buf.extend_from_slice(&c.to_ne_bytes());
            buf.extend_from_slice(&v.to_ne_bytes());
        }
        let _ = self.f.write_all(&buf);
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        unsafe { libc::ioctl(self.f.as_raw_fd(), UI_DEV_DESTROY as _, 0 as libc::c_ulong) };
    }
}

trait NonBlock {
    fn custom_flags_nonblock(&mut self) -> &mut Self;
}
impl NonBlock for std::fs::OpenOptions {
    fn custom_flags_nonblock(&mut self) -> &mut Self {
        use std::os::unix::fs::OpenOptionsExt;
        self.custom_flags(libc::O_NONBLOCK)
    }
}

/// The player's devices on this PC. Each is made the first time it's used (a player with no controller makes none).
#[derive(Default)]
pub struct Input {
    kbd: Option<Dev>,
    mouse: Option<Dev>,
    tablet: Option<Dev>,
    pad: Option<Dev>,
    last_pad: u32,
    /// The first problem, said once to the player.
    pub problem: Option<String>,
}

const PAD_MAP: [(u32, u16); 11] = [
    (pad::A, BTN_SOUTH), (pad::B, BTN_EAST), (pad::X, BTN_NORTH), (pad::Y, BTN_WEST), (pad::LB, BTN_TL), (pad::RB, BTN_TR),
    (pad::BACK, BTN_SELECT), (pad::START, BTN_START), (pad::GUIDE, BTN_MODE), (pad::LS, BTN_THUMBL), (pad::RS, BTN_THUMBR),
];

impl Input {
    fn need<'a>(slot: &'a mut Option<Dev>, problem: &mut Option<String>, make: impl FnOnce() -> Result<Dev, String>) -> Option<&'a mut Dev> {
        if slot.is_none() {
            match make() {
                Ok(d) => *slot = Some(d),
                Err(e) => {
                    if problem.is_none() {
                        eprintln!("hearth-stream-host: {e}");
                        *problem = Some(e);
                    }
                    return None;
                }
            }
        }
        slot.as_mut()
    }

    fn keyboard(&mut self) -> Option<&mut Dev> {
        Self::need(&mut self.kbd, &mut self.problem, || Dev::new("Hearth Stream keyboard", (0x1d6b, 0x0104, 1), &keys::all_linux(), &[], &[]))
    }
    fn mouse(&mut self) -> Option<&mut Dev> {
        Self::need(&mut self.mouse, &mut self.problem, || {
            Dev::new("Hearth Stream mouse", (0x1d6b, 0x0105, 1), &[BTN_LEFT, BTN_RIGHT, BTN_MIDDLE, BTN_SIDE, BTN_EXTRA], &[REL_X, REL_Y, REL_WHEEL, REL_HWHEEL], &[])
        })
    }
    fn tablet(&mut self) -> Option<&mut Dev> {
        Self::need(&mut self.tablet, &mut self.problem, || {
            Dev::new("Hearth Stream pointer", (0x1d6b, 0x0106, 1), &[BTN_LEFT, BTN_RIGHT, BTN_MIDDLE], &[], &[(ABS_X, 0, 65535), (ABS_Y, 0, 65535)])
        })
    }
    fn gamepad(&mut self) -> Option<&mut Dev> {
        Self::need(&mut self.pad, &mut self.problem, || {
            let keys: Vec<u16> = PAD_MAP.iter().map(|(_, k)| *k).collect();
            // An Xbox 360 pad's ids: games and Steam know it without setup.
            Dev::new(
                "Microsoft X-Box 360 pad (Hearth Stream)",
                (0x045e, 0x028e, 0x0110),
                &keys,
                &[],
                &[(ABS_X, -32768, 32767), (ABS_Y, -32768, 32767), (ABS_RX, -32768, 32767), (ABS_RY, -32768, 32767), (ABS_Z, 0, 255), (ABS_RZ, 0, 255), (ABS_HAT0X, -1, 1), (ABS_HAT0Y, -1, 1)],
            )
        })
    }

    pub fn key(&mut self, code: u16, down: bool) {
        if let Some(d) = self.keyboard() {
            d.emit(&[(EV_KEY, code, down as i32)]);
        }
    }

    pub fn text(&mut self, s: &str) {
        for c in s.chars().take(2000) {
            if let Some((k, shift)) = keys::char_keys(c) {
                if let Some(d) = self.keyboard() {
                    if shift {
                        d.emit(&[(EV_KEY, keys::linux::KEY_LEFTSHIFT, 1)]);
                    }
                    d.emit(&[(EV_KEY, k, 1)]);
                    d.emit(&[(EV_KEY, k, 0)]);
                    if shift {
                        d.emit(&[(EV_KEY, keys::linux::KEY_LEFTSHIFT, 0)]);
                    }
                }
            }
        }
    }

    pub fn moved(&mut self, dx: i32, dy: i32) {
        if let Some(d) = self.mouse() {
            d.emit(&[(EV_REL, REL_X, dx), (EV_REL, REL_Y, dy)]);
        }
    }

    pub fn at(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (ax, ay) = scale_to_abs(x, y, w, h);
        if let Some(d) = self.tablet() {
            d.emit(&[(EV_ABS, ABS_X, ax), (EV_ABS, ABS_Y, ay)]);
        }
    }

    pub fn button(&mut self, b: u8, down: bool) {
        let code = match b {
            2 => BTN_MIDDLE,
            3 => BTN_RIGHT,
            4 => BTN_SIDE,
            5 => BTN_EXTRA,
            _ => BTN_LEFT,
        };
        if let Some(d) = self.mouse() {
            d.emit(&[(EV_KEY, code, down as i32)]);
        }
    }

    pub fn scroll(&mut self, v: i32) {
        if let Some(d) = self.mouse() {
            d.emit(&[(EV_REL, REL_WHEEL, v)]);
        }
    }

    pub fn pad(&mut self, buttons: u32, lt: u8, rt: u8, lx: i16, ly: i16, rx: i16, ry: i16) {
        let changed = buttons ^ self.last_pad;
        self.last_pad = buttons;
        let Some(d) = self.gamepad() else { return };
        let mut evs: Vec<(u16, u16, i32)> = Vec::with_capacity(20);
        for (bit, code) in PAD_MAP {
            if changed & bit != 0 {
                evs.push((EV_KEY, code, (buttons & bit != 0) as i32));
            }
        }
        let (hx, hy) = hat(buttons);
        evs.extend_from_slice(&[
            (EV_ABS, ABS_HAT0X, hx),
            (EV_ABS, ABS_HAT0Y, hy),
            // Up is positive in the message, negative on Linux.
            (EV_ABS, ABS_X, lx as i32),
            (EV_ABS, ABS_Y, flip(ly)),
            (EV_ABS, ABS_RX, rx as i32),
            (EV_ABS, ABS_RY, flip(ry)),
            (EV_ABS, ABS_Z, lt as i32),
            (EV_ABS, ABS_RZ, rt as i32),
        ]);
        d.emit(&evs);
    }
}

/// The d-pad as a hat (-1, 0, 1 each way; up is -1 on Linux).
pub fn hat(buttons: u32) -> (i32, i32) {
    let x = (buttons & pad::RIGHT != 0) as i32 - (buttons & pad::LEFT != 0) as i32;
    let y = (buttons & pad::DOWN != 0) as i32 - (buttons & pad::UP != 0) as i32;
    (x, y)
}

/// A stick's Y turned over (-32768 has no positive twin: it becomes 32767).
pub fn flip(v: i16) -> i32 {
    (-(v as i32)).clamp(-32768, 32767)
}

/// A point in a w × h picture as the pointer device's 0..65535.
pub fn scale_to_abs(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let sx = (x.clamp(0, w - 1) as i64 * 65535 / (w - 1).max(1) as i64) as i32;
    let sy = (y.clamp(0, h - 1) as i64 * 65535 / (h - 1).max(1) as i64) as i32;
    (sx, sy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dpad_sticks_and_pointer_land_right() {
        assert_eq!(hat(pad::UP | pad::RIGHT), (1, -1));
        assert_eq!(hat(0), (0, 0));
        assert_eq!(flip(32767), -32767);
        assert_eq!(flip(-32768), 32767);
        assert_eq!(scale_to_abs(0, 0, 1920, 1080), (0, 0));
        assert_eq!(scale_to_abs(1919, 1079, 1920, 1080), (65535, 65535));
        assert_eq!(scale_to_abs(5000, -3, 1920, 1080), (65535, 0));
    }

    #[test]
    fn the_ioctl_structs_are_the_kernels_size() {
        assert_eq!(std::mem::size_of::<UinputSetup>(), 92);
        assert_eq!(std::mem::size_of::<UinputAbsSetup>(), 28);
    }
}
