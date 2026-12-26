//! A virtual keyboard or mouse (/dev/uinput), as python3-evdev's UInput makes it. It's gone when this program is, however it
//! ends, and the kernel then lets go of every key and button it held.

use super::evdev::{Id, EV_KEY, EV_REL, EV_SYN};
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

pub struct Virtual { file: File }

#[repr(C)]
struct Setup { id: Id, name: [u8; 80], ff_effects_max: u32 }

const fn iow(nr: u64, size: usize) -> u64 { 1 << 30 | (size as u64) << 16 | (b'U' as u64) << 8 | nr }

impl Virtual {
    pub fn new(name: &str, keys: &[u16], rel: &[u16]) -> io::Result<Virtual> {
        let file = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        // SAFETY: each request gets the plain number or the struct of the size it names; `s` outlives the call.
        let ask = |req: u64, v: libc::c_ulong| if unsafe { libc::ioctl(fd, req as _, v) } < 0 { Err(io::Error::last_os_error()) } else { Ok(()) };
        for (kind, req, codes) in [(EV_KEY, 101, keys), (EV_REL, 102, rel)] {
            if codes.is_empty() { continue; }
            ask(iow(100, 4), kind as _)?;
            for c in codes { ask(iow(req, 4), *c as _)?; }
        }
        let mut s = Setup { id: Id { bus: 3, vendor: 1, product: 1, version: 1 }, name: [0; 80], ff_effects_max: 0 };
        for (to, b) in s.name[..79].iter_mut().zip(name.bytes()) { *to = b; }
        ask(iow(3, std::mem::size_of::<Setup>()), &s as *const Setup as libc::c_ulong)?;
        ask((b'U' as u64) << 8 | 1, 0)?;
        Ok(Virtual { file })
    }
    pub fn write(&self, kind: u16, code: u16, value: i32) -> io::Result<()> { write_event(&self.file, kind, code, value) }
    pub fn syn(&self) -> io::Result<()> { self.write(EV_SYN, 0, 0) }
}

/// One event into a device (the kernel fills in the time).
pub fn write_event(f: &impl AsRawFd, kind: u16, code: u16, value: i32) -> io::Result<()> {
    // SAFETY: a plain struct, written whole.
    unsafe {
        let mut e: libc::input_event = std::mem::zeroed();
        e.type_ = kind;
        e.code = code;
        e.value = value;
        let size = std::mem::size_of_val(&e);
        if libc::write(f.as_raw_fd(), &e as *const _ as *const libc::c_void, size) == size as isize { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
}
