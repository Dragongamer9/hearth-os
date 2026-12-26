//! Keyboards, mice and controllers from the kernel (/dev/input/event*), as python3-evdev reads them.

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;
pub const EV_ABS: u16 = 3;
pub const EV_MSC: u16 = 4;
pub const EV_SW: u16 = 5;
pub const EV_FF: u16 = 0x15;

const fn ioc(dir: u64, nr: u64, size: usize) -> u64 { dir << 30 | (size as u64) << 16 | (b'E' as u64) << 8 | nr }
const READ: u64 = 2;
const WRITE: u64 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct AbsInfo { pub value: i32, pub min: i32, pub max: i32, pub fuzz: i32, pub flat: i32, pub resolution: i32 }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Id { pub bus: u16, pub vendor: u16, pub product: u16, pub version: u16 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event { pub kind: u16, pub code: u16, pub value: i32, pub sec: i64, pub usec: i64 }

pub struct Device { pub path: PathBuf, pub name: String, file: File }
impl AsRawFd for Device { fn as_raw_fd(&self) -> RawFd { self.file.as_raw_fd() } }

/// evdev.list_devices(): every event device this person may read and write, in the folder's own order.
pub fn list() -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir("/dev/input") else { return Vec::new() };
    rd.flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event")))
        .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.file_type().is_char_device()) && super::files::access(p, libc::R_OK | libc::W_OK))
        .collect()
}

impl Device {
    pub fn open(path: &Path) -> io::Result<Device> {
        let o = |w| std::fs::OpenOptions::new().read(true).write(w).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(path);
        let file = o(true).or_else(|_| o(false))?;
        let mut d = Device { path: path.to_path_buf(), name: String::new(), file };
        d.name = d.text(0x06)?;
        Ok(d)
    }
    fn ioctl<T>(&self, req: u64, arg: *mut T) -> io::Result<i32> {
        // SAFETY: every caller passes memory as big as the size in `req` (or a plain number the kernel doesn't follow).
        let r = unsafe { libc::ioctl(self.file.as_raw_fd(), req as _, arg) };
        if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r) }
    }
    fn text(&self, nr: u64) -> io::Result<String> {
        let mut b = [0u8; 256];
        let n = self.ioctl(ioc(READ, nr, b.len()), b.as_mut_ptr())? as usize;
        let b = &b[..n.min(b.len())];
        Ok(String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).into_owned())
    }
    /// Where it's connected ("" when it doesn't say).
    pub fn phys(&self) -> String { self.text(0x07).unwrap_or_default() }
    /// Its serial number or Bluetooth address ("" when it doesn't say).
    pub fn uniq(&self) -> String { self.text(0x08).unwrap_or_default() }
    pub fn id(&self) -> Id { let mut i = Id::default(); let _ = self.ioctl(ioc(READ, 0x02, 8), &mut i); i }
    fn bits(&self, nr: u64) -> Vec<u16> {
        let mut b = [0u8; 96];   // KEY_MAX is 0x2ff: 96 bytes
        match self.ioctl(ioc(READ, nr, b.len()), b.as_mut_ptr()) {
            Ok(_) => (0..b.len() * 8).filter(|i| b[i / 8] >> (i % 8) & 1 == 1).map(|i| i as u16).collect(),
            Err(_) => Vec::new(),
        }
    }
    /// The codes it can send of one kind (EV_KEY: its keys and buttons). Kind 0: the kinds.
    pub fn codes(&self, kind: u16) -> Vec<u16> { self.bits(0x20 + kind as u64) }
    /// The keys and buttons held down right now.
    pub fn held(&self) -> Vec<u16> { self.bits(0x18) }
    /// Marked as motion sensors (INPUT_PROP_ACCELEROMETER).
    pub fn is_accelerometer(&self) -> bool { self.bits(0x09).contains(&6) }
    pub fn abs(&self, code: u16) -> io::Result<AbsInfo> { let mut a = AbsInfo::default(); self.ioctl(ioc(READ, 0x40 + code as u64, 24), &mut a)?; Ok(a) }
    /// Holds it for this program alone (EVIOCGRAB), or lets it go. Closing it, in any way, lets it go too.
    pub fn grab(&self, on: bool) -> io::Result<()> { self.ioctl(ioc(WRITE, 0x90, 4), on as usize as *mut u8).map(|_| ()) }
    /// Uploads a rumble (strong and weak motor, for `ms`); its number, for `play` and `forget`.
    pub fn rumble(&self, strong: u16, weak: u16, ms: u16) -> io::Result<i16> {
        #[repr(C, align(8))]
        struct Effect { kind: u16, id: i16, direction: u16, trigger: [u16; 2], replay: [u16; 2], pad: u16, motors: [u16; 2], rest: [u16; 14] }
        const FF_RUMBLE: u16 = 0x50;
        let mut e = Effect { kind: FF_RUMBLE, id: -1, direction: 0, trigger: [0; 2], replay: [ms, 0], pad: 0, motors: [strong, weak], rest: [0; 14] };
        const { assert!(std::mem::size_of::<Effect>() == 48) };
        self.ioctl(ioc(WRITE, 0x80, 48), &mut e)?;
        Ok(e.id)
    }
    pub fn play(&self, effect: i16, on: bool) -> io::Result<()> { super::uinput::write_event(&self.file, EV_FF, effect as u16, on as i32) }
    pub fn forget(&self, effect: i16) -> io::Result<()> { self.ioctl(ioc(WRITE, 0x81, 4), effect as i32 as usize as *mut u8).map(|_| ()) }
    /// What it sent since last time (up to 64 at once). WouldBlock: nothing. Another error: it's gone.
    pub fn read(&self) -> io::Result<Vec<Event>> {
        // SAFETY: plain numbers; read fills at most the whole array and says how much.
        unsafe {
            let mut b: [libc::input_event; 64] = std::mem::zeroed();
            let n = libc::read(self.file.as_raw_fd(), b.as_mut_ptr() as *mut libc::c_void, std::mem::size_of_val(&b));
            if n < 0 { return Err(io::Error::last_os_error()); }
            Ok(b[..n as usize / std::mem::size_of::<libc::input_event>()].iter()
                .map(|e| Event { kind: e.type_, code: e.code, value: e.value, sec: e.time.tv_sec as i64, usec: e.time.tv_usec as i64 }).collect())
        }
    }
}

/// Waits until one of these has something (or is gone), for at most `seconds` (None: for ever). The ones that do.
pub fn wait(fds: &[RawFd], seconds: Option<f64>) -> Vec<RawFd> {
    let mut p: Vec<libc::pollfd> = fds.iter().map(|fd| libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 }).collect();
    let ms = seconds.map(|s| (s.max(0.0) * 1000.0).ceil() as i32).unwrap_or(-1);
    super::busy::idle();
    // SAFETY: p is a list of p.len() entries.
    let n = unsafe { libc::poll(p.as_mut_ptr(), p.len() as libc::nfds_t, ms) };
    super::busy::busy();
    if n <= 0 { return Vec::new(); }
    p.iter().filter(|x| x.revents != 0).map(|x| x.fd).collect()
}
