//! A pretend controller or touch screen for the installer's tests, made through the kernel's own uinput, so what it does goes
//! the whole way a real one's goes. Only ever put into a test's virtual PC. One command a line:
//!   hands pad      BUTTON MS          a b x y lb rb view menu up down left right
//!   hands touch    X Y MS             a finger on a spot (0 to 32767 across and down)
//!                  X Y MS X2 Y2       ... that slides to another
//!   hands mouse    X Y MS             a click there (0 to 32767 across and down), held that long
//!                  X Y MS 0 N         its wheel there, N notches (up; less than 0: down)

use std::io::{BufRead, Write};
use std::os::fd::AsRawFd;
use std::thread::sleep;
use std::time::Duration;

unsafe extern "C" {
    fn ioctl(fd: i32, request: i32, ...) -> i32;
}

const fn iow(nr: u32, size: u32) -> i32 {
    ((1 << 30) | (size << 16) | (0x55 << 8) | nr) as i32
}
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const PAD: [(&str, u16); 8] = [("a", 0x130), ("b", 0x131), ("x", 0x133), ("y", 0x134), ("lb", 0x136), ("rb", 0x137), ("view", 0x13a), ("menu", 0x13b)];
const FINGER: u16 = 0x14a;
const LEFT: u16 = 0x110;
const WHEEL: u16 = 8;

struct Dev(std::fs::File);

impl Dev {
    fn set(&self, nr: u32, v: i32) {
        assert!(unsafe { ioctl(self.0.as_raw_fd(), iow(nr, 4), v) } >= 0, "uinput {nr} {v}: {}", std::io::Error::last_os_error());
    }
    fn new(name: &str, id: [u16; 4], keys: &[u16], abs: &[(u16, i32, i32)], direct: bool, wheel: bool) -> Dev {
        let d = Dev(std::fs::OpenOptions::new().write(true).open("/dev/uinput").expect("/dev/uinput"));
        d.set(100, EV_KEY.into());
        d.set(100, EV_ABS.into());
        keys.iter().for_each(|k| d.set(101, (*k).into()));
        if wheel {
            d.set(100, EV_REL.into());
            d.set(102, WHEEL.into());
        }
        if direct {
            d.set(110, 1); // INPUT_PROP_DIRECT: a screen, not a touchpad
        }
        for (code, lo, hi) in abs {
            d.set(103, (*code).into());
            // struct uinput_abs_setup: the code, then value, least, most, fuzz, flat, resolution
            let mut s = [0i32; 7];
            (s[0], s[2], s[3]) = ((*code).into(), *lo, *hi);
            assert!(unsafe { ioctl(d.0.as_raw_fd(), iow(4, 28), s.as_ptr()) } >= 0, "axis {code}");
        }
        // struct uinput_setup: bus, maker, product, version, an 80 letter name, force feedback effects
        let mut s = [0u8; 92];
        id.iter().enumerate().for_each(|(i, v)| s[i * 2..i * 2 + 2].copy_from_slice(&v.to_ne_bytes()));
        s[8..8 + name.len()].copy_from_slice(name.as_bytes());
        assert!(unsafe { ioctl(d.0.as_raw_fd(), iow(3, 92), s.as_ptr()) } >= 0, "setup");
        assert!(unsafe { ioctl(d.0.as_raw_fd(), 0x5501) } >= 0, "create");
        d
    }
    /// These changes at once, then the end of them.
    fn send(&mut self, v: &[(u16, u16, i32)]) {
        for (t, c, x) in v.iter().chain(&[(0, 0, 0)]) {
            let mut e = [0u8; 24];
            e[16..18].copy_from_slice(&t.to_ne_bytes());
            e[18..20].copy_from_slice(&c.to_ne_bytes());
            e[20..].copy_from_slice(&x.to_ne_bytes());
            self.0.write_all(&e).expect("an event");
        }
    }
}

fn main() {
    let what = std::env::args().nth(1).unwrap_or_default();
    let (pad, mouse) = (what == "pad", what == "mouse");
    let mut d = if pad {
        // a wired Xbox pad (0x03: USB)
        Dev::new("Microsoft X-Box 360 pad", [3, 0x045e, 0x028e, 0x0114], &PAD.map(|p| p.1), &[(0, -32768, 32767), (1, -32768, 32767), (0x10, -1, 1), (0x11, -1, 1)], false, false)
    } else if mouse {
        // one that says where it is, as a virtual PC's does: a test can put it on a spot
        Dev::new("Mouse", [3, 0x1234, 0x0002, 1], &[LEFT, 0x111, 0x112], &[(0, 0, 32767), (1, 0, 32767)], false, true)
    } else {
        Dev::new("Touchscreen", [3, 0x1234, 0x0001, 1], &[FINGER], &[(0, 0, 32767), (1, 0, 32767), (0x2f, 0, 9), (0x35, 0, 32767), (0x36, 0, 32767), (0x39, 0, 65535)], true, false)
    };
    println!("ready");
    let mut n = 0;
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let w: Vec<&str> = l.split_whitespace().collect();
        let num = |i: usize| w.get(i).and_then(|x| x.parse::<i32>().ok());
        let wait = |ms: i32| sleep(Duration::from_millis(ms.max(1) as u64));
        if pad {
            let (Some(name), Some(ms)) = (w.first(), num(1)) else { continue };
            let (down, up) = match *name {
                "up" => ((EV_ABS, 0x11, -1), (EV_ABS, 0x11, 0)),
                "down" => ((EV_ABS, 0x11, 1), (EV_ABS, 0x11, 0)),
                "left" => ((EV_ABS, 0x10, -1), (EV_ABS, 0x10, 0)),
                "right" => ((EV_ABS, 0x10, 1), (EV_ABS, 0x10, 0)),
                b => match PAD.iter().find(|p| p.0 == b) {
                    Some(p) => ((EV_KEY, p.1, 1), (EV_KEY, p.1, 0)),
                    None => continue,
                },
            };
            d.send(&[down]);
            wait(ms);
            d.send(&[up]);
        } else if mouse {
            let (Some(x), Some(y), Some(ms)) = (num(0), num(1), num(2)) else { continue };
            d.send(&[(EV_ABS, 0, x), (EV_ABS, 1, y)]);
            wait(40);
            if let Some(n) = num(4) {
                for _ in 0..n.abs() {
                    d.send(&[(EV_REL, WHEEL, n.signum())]);
                    wait(20);
                }
            } else {
                d.send(&[(EV_KEY, LEFT, 1)]);
                wait(ms);
                d.send(&[(EV_KEY, LEFT, 0)]);
            }
        } else {
            let (Some(x), Some(y), Some(ms)) = (num(0), num(1), num(2)) else { continue };
            n += 1;
            d.send(&[(EV_ABS, 0x2f, 0), (EV_ABS, 0x39, n), (EV_ABS, 0x35, x), (EV_ABS, 0x36, y), (EV_KEY, FINGER, 1), (EV_ABS, 0, x), (EV_ABS, 1, y)]);
            if let (Some(x2), Some(y2)) = (num(3), num(4)) {
                for i in 1..=20 {
                    wait(ms / 20);
                    let (a, b) = (x + (x2 - x) * i / 20, y + (y2 - y) * i / 20);
                    d.send(&[(EV_ABS, 0x35, a), (EV_ABS, 0x36, b), (EV_ABS, 0, a), (EV_ABS, 1, b)]);
                }
                wait(150); // still before it lets go: no flick
            } else {
                wait(ms);
            }
            d.send(&[(EV_ABS, 0x39, -1), (EV_KEY, FINGER, 0)]);
        }
    }
}
