//! Linux's block devices that a program answers for (ublk; include/uapi/linux/ublk_cmd.h of the kernel we build): making one, starting
//! it, taking over one whose program ended, and taking it away.

use std::os::fd::AsRawFd;

const fn code(nr: u32, size: u32) -> u32 {
    (3 << 30) | (size << 16) | ((b'u' as u32) << 8) | nr
}
const ADD: u32 = code(0x04, 32);
const DEL: u32 = code(0x05, 32);
const START: u32 = code(0x06, 32);
const STOP: u32 = code(0x07, 32);
const SET: u32 = code(0x08, 32);
const AGAIN: u32 = code(0x10, 32);
const AGAIN_DONE: u32 = code(0x11, 32);
pub const FETCH: u32 = code(0x20, 16);
pub const COMMIT: u32 = code(0x21, 16);
/// Recoverable, what was being asked is asked again; ioctl-style codes; its contents aren't searched for partitions.
const FLAGS: u64 = (1 << 3) | (1 << 4) | (1 << 6) | (1 << 18);
pub const READ: u32 = 0;
pub const WRITE: u32 = 1;
pub const FLUSH: u32 = 2;
pub const DEPTH: u16 = 32;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Cmd {
    dev: u32,
    queue: u16,
    len: u16,
    addr: u64,
    data: u64,
    path_len: u16,
    pad: u16,
    reserved: u32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Info {
    queues: u16,
    depth: u16,
    state: u16,
    desc: u16,
    max_io: u32,
    dev: u32,
    pid: i32,
    pad: u32,
    flags: u64,
    own_flags: u64,
    uid: u32,
    gid: u32,
    reserved: [u64; 2],
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Params {
    len: u32,
    types: u32,
    attrs: u32,
    shifts: [u8; 4],
    max_sectors: u32,
    chunk_sectors: u32,
    sectors: u64,
    virt_mask: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IoCmd {
    pub queue: u16,
    pub tag: u16,
    pub result: i32,
    pub addr: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Desc {
    pub op: u32,
    pub sectors: u32,
    pub start: u64,
    pub addr: u64,
}

pub struct Control {
    file: std::fs::File,
    ring: io_uring::IoUring<io_uring::squeue::Entry128, io_uring::cqueue::Entry>,
}

fn said(r: i32, what: &str) -> Result<i32, String> {
    if r < 0 { Err(format!("{what} ({})", std::io::Error::from_raw_os_error(-r))) } else { Ok(r) }
}

impl Control {
    pub fn open() -> Result<Control, String> {
        let _ = std::process::Command::new("/sbin/modprobe").arg("ublk_drv").status();
        let file = std::fs::OpenOptions::new().read(true).write(true).open("/dev/ublk-control").map_err(|e| format!("this system's kernel can't do it (ublk: {e})"))?;
        let ring = io_uring::IoUring::<io_uring::squeue::Entry128, io_uring::cqueue::Entry>::builder().build(4).map_err(|e| e.to_string())?;
        Ok(Control { file, ring })
    }

    fn cmd(&mut self, op: u32, c: Cmd) -> i32 {
        let mut raw = [0u8; 80];
        raw[..32].copy_from_slice(&unsafe { std::mem::transmute::<Cmd, [u8; 32]>(c) });
        let e = io_uring::opcode::UringCmd80::new(io_uring::types::Fd(self.file.as_raw_fd()), op).cmd(raw).build();
        if unsafe { self.ring.submission().push(&e) }.is_err() {
            return -libc::EBUSY;
        }
        loop {
            match self.ring.submit_and_wait(1) {
                Err(e) if e.raw_os_error() == Some(libc::EINTR) => continue,
                Err(_) => return -libc::EIO,
                Ok(_) => {}
            }
            if let Some(c) = self.ring.completion().next() {
                return c.result();
            }
        }
    }

    fn simple(&mut self, op: u32, dev: u32, data: u64) -> i32 {
        self.cmd(op, Cmd { dev, queue: u16::MAX, data, ..Default::default() })
    }

    /// A new one of `size` bytes: its number.
    pub fn add(&mut self, size: u64) -> Result<u32, String> {
        let mut i = Info { queues: 1, depth: DEPTH, max_io: crate::card::IO as u32, dev: u32::MAX, pid: std::process::id() as i32, flags: FLAGS, ..Default::default() };
        let r = self.cmd(ADD, Cmd { dev: u32::MAX, queue: u16::MAX, len: std::mem::size_of::<Info>() as u16, addr: &mut i as *mut _ as u64, ..Default::default() });
        said(r, "the kernel didn't make the drive")?;
        let p = Params { len: std::mem::size_of::<Params>() as u32, types: 1, shifts: [12, 12, 12, 12], max_sectors: (crate::card::IO >> 9) as u32, sectors: size >> 9, ..Default::default() };
        let r = self.cmd(SET, Cmd { dev: i.dev, queue: u16::MAX, len: p.len as u16, addr: &p as *const _ as u64, ..Default::default() });
        said(r, "the kernel didn't take the drive's size").inspect_err(|_| self.del(i.dev))?;
        Ok(i.dev)
    }

    pub fn start(&mut self, dev: u32) -> Result<i32, String> {
        said(self.simple(START, dev, std::process::id() as u64), "the kernel didn't start the drive")
    }
    /// Takes over one whose program ended: first this, then all its requests are fetched, then `taken`.
    pub fn take_over(&mut self, dev: u32) -> Result<i32, String> {
        let begun = std::time::Instant::now();
        loop {
            let r = self.simple(AGAIN, dev, 0);
            if r != -libc::EBUSY || begun.elapsed().as_secs() > 20 {
                return said(r, "it couldn't be taken over");
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    pub fn taken(&mut self, dev: u32) -> Result<i32, String> {
        said(self.simple(AGAIN_DONE, dev, std::process::id() as u64), "it couldn't be taken over")
    }
    /// What's asked of it from now on is answered with an error: a program is told, it doesn't wait for ever.
    pub fn stop(&mut self, dev: u32) {
        self.simple(STOP, dev, 0);
    }
    pub fn del(&mut self, dev: u32) {
        self.simple(DEL, dev, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_the_kernel_has_them() {
        assert_eq!((std::mem::size_of::<Cmd>(), std::mem::size_of::<Info>(), std::mem::size_of::<IoCmd>(), std::mem::size_of::<Desc>()), (32, 64, 16, 24));
        assert_eq!((std::mem::size_of::<Params>(), std::mem::offset_of!(Params, sectors)), (40, 24));
        assert_eq!((ADD, FETCH), (0xc020_7504, 0xc010_7520));
    }
}
