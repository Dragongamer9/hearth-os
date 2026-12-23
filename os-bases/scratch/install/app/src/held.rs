//! What's held down on a controller right now (hearth_ui::pad tells about presses, not about letting go): for holding A to
//! erase, and for a direction that goes on while it's held.

use std::os::fd::AsRawFd;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub a: bool,
    /// Across and down, -1 to 1.
    pub x: i8,
    pub y: i8,
}

const A: usize = 0x130;

fn asked(nr: u64, len: u64) -> u64 {
    (2 << 30) | (len << 16) | (0x45 << 8) | nr
}

/// Asked of every controller there is (opened for the question only: this runs only while something is held).
pub fn now() -> Held {
    let mut h = Held::default();
    for e in std::fs::read_dir("/dev/input").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("event")) {
        let Ok(f) = std::fs::File::open(e.path()) else { continue };
        let (mut can, mut keys) = ([0u8; 96], [0u8; 96]);
        // SAFETY: each buffer is as long as its request says.
        unsafe {
            if libc::ioctl(f.as_raw_fd(), asked(0x21, 96) as _, can.as_mut_ptr()) < 0 || libc::ioctl(f.as_raw_fd(), asked(0x18, 96) as _, keys.as_mut_ptr()) < 0 {
                continue;
            }
        }
        let bit = |b: &[u8; 96], n: usize| b[n / 8] >> (n % 8) & 1 == 1;
        if !bit(&can, A) {
            continue;
        }
        h.a |= bit(&keys, A);
        let abs = |code: u64| {
            let mut v = [0i32; 6];
            let ok = unsafe { libc::ioctl(f.as_raw_fd(), asked(0x40 + code, 24) as _, v.as_mut_ptr()) } >= 0;
            if ok && v[2] > v[1] { ((v[0] - v[1]) as f32 / (v[2] - v[1]) as f32) * 2.0 - 1.0 } else { 0.0 }
        };
        let way = |v: f32| if v > 0.6 { 1 } else if v < -0.6 { -1 } else { 0 };
        for (dpad, stick, less, more, out) in [(0x10, 0x00, 0x222, 0x223, 0), (0x11, 0x01, 0x220, 0x221, 1)] {
            let v = [way(abs(dpad)), way(abs(stick)), bit(&keys, more) as i8 - bit(&keys, less) as i8].into_iter().find(|v| *v != 0).unwrap_or(0);
            if v != 0 {
                *(if out == 0 { &mut h.x } else { &mut h.y }) = v;
            }
        }
    }
    h
}
