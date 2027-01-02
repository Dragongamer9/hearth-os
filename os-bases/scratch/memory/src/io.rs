//! Answers the kernel for the drive that's lent: one thread that never asks for memory, never waits for the graphics card, and never
//! touches anything that could be on the drive it answers for.
//!
//! **Everything is on the PC's own drive, always.** A page is written there before the kernel hears that it's written. The card has a copy,
//! to read it back quicker. So whatever happens to the card (a game wants it, its driver starts over, it hangs), nothing of anybody's is
//! gone: the next read comes from the drive.

use crate::card::{Card, Done, Job, IO, SLOTS};
use crate::ublk::{self, Desc, IoCmd, DEPTH};
use io_uring::{cqueue, opcode, squeue, types, IoUring};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the card may take for a read before the drive is asked instead, and the card isn't used any more.
const PATIENCE: Duration = Duration::from_millis(300);
const PAGE: u64 = 4096;
const VALID: u32 = 1 << 31;

/// What the thread that answers and the ones that watch tell each other.
#[derive(Default)]
pub struct Shared {
    /// Give the card's memory back now.
    pub drop_card: AtomicBool,
    pub has_card: AtomicBool,
    pub from_card: AtomicU64,
    pub from_drive: AtomicU64,
    pub written: AtomicU64,
    /// The drive said no to something: what was on it can't be relied on.
    pub drive_failed: AtomicBool,
    /// Why the card isn't used any more.
    pub why: Mutex<Option<String>>,
    /// A card to use from now on.
    pub next: Mutex<Option<Link>>,
}

/// The card's thread, seen from here.
pub struct Link {
    pub jobs: SyncSender<Job>,
    pub done: Receiver<Done>,
    pub staging: *mut u8,
    pub size: u64,
}
unsafe impl Send for Link {}

impl Link {
    pub fn to(card: Card, wake: i32) -> Link {
        let (jobs, rx) = std::sync::mpsc::sync_channel(SLOTS * 2 + 2);
        let (tx, done) = std::sync::mpsc::sync_channel(SLOTS * 2 + 2);
        let l = Link { jobs, done, staging: card.staging(), size: card.size };
        let _ = std::thread::Builder::new().name("card".into()).spawn(move || card.run(rx, tx, wake));
        l
    }
}

/// Which pages the card has a good copy of. Each write gets a number; a copy only counts when nothing was written there since.
pub struct Marks {
    v: Vec<u32>,
    count: u32,
}
impl Marks {
    pub fn new(size: u64) -> Marks {
        Marks { v: vec![0; (size / PAGE) as usize], count: 0 }
    }
    fn all(&self, off: u64, len: u32) -> std::ops::Range<usize> {
        (off / PAGE) as usize..((off + len as u64).div_ceil(PAGE) as usize).min(self.v.len())
    }
    pub fn wrote(&mut self, off: u64, len: u32) -> u32 {
        self.count = (self.count + 1) & !VALID;
        if self.count == 0 {
            // (after two thousand million writes the numbers begin again: then nothing old counts)
            self.v.fill(0);
            self.count = 1;
        }
        let (r, c) = (self.all(off, len), self.count);
        self.v[r].fill(c);
        c
    }
    pub fn copied(&mut self, off: u64, len: u32, mark: u32) {
        let r = self.all(off, len);
        self.v[r].iter_mut().filter(|v| **v & !VALID == mark).for_each(|v| *v |= VALID);
    }
    pub fn good(&self, off: u64, len: u32) -> bool {
        self.v[self.all(off, len)].iter().all(|v| v & VALID != 0)
    }
    pub fn now(&self) -> u32 {
        self.count
    }
    /// Nothing was written there since `then`.
    pub fn still(&self, off: u64, len: u32, then: u32) -> bool {
        self.v[self.all(off, len)].iter().all(|v| v & !VALID <= then)
    }
    pub fn none(&mut self) {
        self.v.iter_mut().for_each(|v| *v &= !VALID);
    }
}

#[derive(Clone, Copy)]
enum Slot {
    Free,
    /// Being copied to the card.
    Out,
    /// A read for this request, asked at this time.
    In(u16, Instant),
}
#[derive(Clone, Copy, Default)]
struct Ask {
    op: u32,
    off: u64,
    len: u32,
    then: u32,
    tries: u32,
}

const FROM_KERNEL: u64 = 0;
const FROM_DRIVE: u64 = 1 << 32;
const WOKEN: u64 = 2 << 32;

pub struct Server {
    ring: IoUring<squeue::Entry, cqueue::Entry>,
    dev: File,
    drive: File,
    descs: *const Desc,
    bufs: *mut u8,
    marks: Marks,
    asks: [Ask; DEPTH as usize],
    slots: [Slot; SLOTS],
    card: Option<Link>,
    wake: i32,
    woken: Box<u64>,
    shared: std::sync::Arc<Shared>,
    size: u64,
}

/// Memory of its own, there from the start, whole pages (the drive is written without the kernel's cache).
fn pages(n: usize) -> *mut u8 {
    unsafe {
        let p = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_POPULATE, -1, 0);
        assert!(p != libc::MAP_FAILED, "no memory");
        std::ptr::write_bytes(p as *mut u8, 0, n);
        p as *mut u8
    }
}

impl Server {
    pub fn new(id: u32, drive: File, size: u64, wake: i32, shared: std::sync::Arc<Shared>) -> Result<Server, String> {
        let e = |w: &str| format!("{w}: {}", std::io::Error::last_os_error());
        let dev = std::fs::OpenOptions::new().read(true).write(true).open(format!("/dev/ublkc{id}")).map_err(|x| format!("/dev/ublkc{id}: {x}"))?;
        let n = (DEPTH as usize * std::mem::size_of::<Desc>()).next_multiple_of(4096);
        let descs = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_SHARED | libc::MAP_POPULATE, dev.as_raw_fd(), 0) };
        if descs == libc::MAP_FAILED {
            return Err(e("the kernel's list of requests"));
        }
        let ring = IoUring::new(256).map_err(|x| x.to_string())?;
        Ok(Server { ring, dev, drive, descs: descs as *const Desc, bufs: pages(DEPTH as usize * IO), marks: Marks::new(size), asks: Default::default(), slots: [Slot::Free; SLOTS], card: None, wake, woken: Box::new(0), shared, size })
    }

    fn push(&mut self, e: squeue::Entry) {
        while unsafe { self.ring.submission().push(&e) }.is_err() {
            let _ = self.ring.submit();
        }
    }
    fn buf(&self, tag: u16) -> *mut u8 {
        unsafe { self.bufs.add(tag as usize * IO) }
    }
    fn to_kernel(&mut self, op: u32, tag: u16, result: i32) {
        let c = IoCmd { queue: 0, tag, result, addr: self.buf(tag) as u64 };
        let raw = unsafe { std::mem::transmute::<IoCmd, [u8; 16]>(c) };
        self.push(opcode::UringCmd16::new(types::Fd(self.dev.as_raw_fd()), op).cmd(raw).build().user_data(FROM_KERNEL | tag as u64));
    }
    fn ask_drive(&mut self, tag: u16) {
        let (a, f, b) = (self.asks[tag as usize], types::Fd(self.drive.as_raw_fd()), self.buf(tag));
        let e = if a.op == ublk::WRITE { opcode::Write::new(f, b, a.len).offset(a.off).build() } else { opcode::Read::new(f, b, a.len).offset(a.off).build() };
        self.push(e.user_data(FROM_DRIVE | tag as u64));
    }
    fn listen(&mut self) {
        let p = &mut *self.woken as *mut u64 as *mut u8;
        self.push(opcode::Read::new(types::Fd(self.wake), p, 8).build().user_data(WOKEN));
    }

    /// A free slot; some are kept for reads, which somebody is waiting for.
    fn slot(&self, read: bool) -> Option<usize> {
        self.slots.iter().position(|s| matches!(s, Slot::Free)).filter(|_| read || self.slots.iter().filter(|s| matches!(s, Slot::Free)).count() > SLOTS / 4)
    }
    fn on_card(&self, off: u64, len: u32) -> bool {
        self.card.as_ref().is_some_and(|c| off + len as u64 <= c.size)
    }
    /// The same bytes to the card too, when it has room for more work.
    fn copy_out(&mut self, tag: u16, mark: u32) {
        let a = self.asks[tag as usize];
        let (true, Some(s)) = (self.on_card(a.off, a.len), self.slot(false)) else { return };
        let Some(c) = &self.card else { return };
        unsafe { std::ptr::copy_nonoverlapping(self.buf(tag), c.staging.add(s * IO), a.len as usize) };
        if c.jobs.try_send(Job::Put(s, a.off, a.len, mark)).is_ok() {
            self.slots[s] = Slot::Out;
        }
    }

    /// The card isn't used any more. What was being read from it is read from the drive; the slots a hanging card may still write in are
    /// never looked at again.
    fn without_card(&mut self, why: Option<String>) {
        if let Some(c) = self.card.take() {
            let _ = c.jobs.try_send(Job::Stop);
            self.marks.none();
            self.shared.has_card.store(false, SeqCst);
            if let (Some(w), Ok(mut s)) = (why, self.shared.why.try_lock()) {
                *s = Some(w);
            }
            for i in 0..SLOTS {
                if let Slot::In(tag, _) = std::mem::replace(&mut self.slots[i], Slot::Free) {
                    self.ask_drive(tag);
                }
            }
        }
    }

    fn asked(&mut self, tag: u16) {
        let d = unsafe { std::ptr::read_volatile(self.descs.add(tag as usize)) };
        let a = Ask { op: d.op & 0xff, off: d.start << 9, len: d.sectors << 9, then: self.marks.now(), tries: 0 };
        self.asks[tag as usize] = a;
        if a.op == ublk::FLUSH {
            return self.to_kernel(ublk::COMMIT, tag, 0);
        }
        if a.off + a.len as u64 > self.size || a.len as usize > IO || a.op > ublk::WRITE {
            return self.to_kernel(ublk::COMMIT, tag, -libc::EINVAL);
        }
        if a.op == ublk::WRITE {
            let m = self.marks.wrote(a.off, a.len);
            self.copy_out(tag, m);
            self.shared.written.fetch_add(a.len as u64, Relaxed);
            return self.ask_drive(tag);
        }
        if self.on_card(a.off, a.len) && self.marks.good(a.off, a.len) {
            if let (Some(s), Some(c)) = (self.slot(true), &self.card) {
                if c.jobs.try_send(Job::Get(s, a.off, a.len)).is_ok() {
                    self.slots[s] = Slot::In(tag, Instant::now());
                    return;
                }
            }
        }
        self.ask_drive(tag)
    }

    fn drive_said(&mut self, tag: u16, r: i32) {
        let a = self.asks[tag as usize];
        if r == a.len as i32 {
            if a.op == ublk::READ {
                self.shared.from_drive.fetch_add(r as u64, Relaxed);
                if self.marks.still(a.off, a.len, a.then) {
                    let m = self.marks.wrote(a.off, a.len);
                    self.copy_out(tag, m);
                }
            }
            return self.to_kernel(ublk::COMMIT, tag, r);
        }
        // No memory for it right now, or interrupted: again, a little later.
        if a.tries < 2000 && (r >= 0 || [libc::EAGAIN, libc::EINTR, libc::ENOMEM].contains(&-r)) {
            self.asks[tag as usize].tries += 1;
            std::thread::sleep(Duration::from_millis(2));
            return self.ask_drive(tag);
        }
        self.shared.drive_failed.store(true, SeqCst);
        self.marks.wrote(a.off, a.len);
        self.to_kernel(ublk::COMMIT, tag, -libc::EIO)
    }

    fn card_said(&mut self) {
        while let Some(Ok(d)) = self.card.as_ref().map(|c| c.done.try_recv()) {
            match d {
                Done::Put(s, off, len, m) => {
                    self.marks.copied(off, len, m);
                    self.slots[s] = Slot::Free;
                }
                Done::Get(s) => {
                    if let Slot::In(tag, _) = std::mem::replace(&mut self.slots[s], Slot::Free) {
                        let (n, from) = (self.asks[tag as usize].len, self.card.as_ref().map(|c| c.staging));
                        if let Some(p) = from {
                            unsafe { std::ptr::copy_nonoverlapping(p.add(s * IO), self.buf(tag), n as usize) };
                        }
                        self.shared.from_card.fetch_add(n as u64, Relaxed);
                        self.to_kernel(ublk::COMMIT, tag, n as i32);
                    }
                }
                Done::Failed(w) => return self.without_card(Some(w)),
            }
        }
    }

    /// Until the drive is taken away. `ready` is told once everything can be asked.
    pub fn run(mut self, ready: SyncSender<()>) {
        crate::flusher();
        for tag in 0..DEPTH {
            self.to_kernel(ublk::FETCH, tag, -1);
        }
        self.listen();
        let _ = self.ring.submit();
        let _ = ready.send(());
        let mut live = DEPTH as usize;
        while live > 0 {
            let waits = self.slots.iter().any(|s| matches!(s, Slot::In(..)));
            let ts = types::Timespec::new().nsec(if waits { 50_000_000 } else { 999_000_000 });
            // (a time that passed comes back as an error, and isn't one)
            let _ = self.ring.submitter().submit_with_args(1, &types::SubmitArgs::new().timespec(&ts));
            loop {
                let Some((u, r)) = self.ring.completion().next().map(|c| (c.user_data(), c.result())) else { break };
                let tag = u as u16;
                match u & (0xffff << 32) {
                    FROM_KERNEL if r < 0 => live -= 1,
                    FROM_KERNEL => self.asked(tag),
                    FROM_DRIVE => self.drive_said(tag, r),
                    _ => self.listen(),
                }
            }
            self.card_said();
            let late = self.slots.iter().any(|s| matches!(s, Slot::In(_, t) if t.elapsed() > PATIENCE));
            if late {
                self.without_card(Some("the graphics card didn't answer".into()));
            }
            if self.shared.drop_card.swap(false, SeqCst) {
                self.without_card(None);
            }
            if self.card.is_none() {
                if let Some(l) = self.shared.next.try_lock().ok().and_then(|mut n| n.take()) {
                    self.slots = [Slot::Free; SLOTS];
                    self.card = Some(l);
                    self.shared.has_card.store(true, SeqCst);
                }
            }
        }
        self.without_card(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_copy_counts_only_when_nothing_was_written_since() {
        let mut m = Marks::new(64 << 12);
        let a = m.wrote(0, 8192);
        assert!(!m.good(0, 4096));
        let b = m.wrote(4096, 4096);
        m.copied(0, 8192, a);
        assert!(m.good(0, 4096) && !m.good(0, 8192), "the second page was written again");
        m.copied(4096, 4096, b);
        assert!(m.good(0, 8192));
        let then = m.now();
        assert!(m.still(0, 8192, then));
        m.wrote(0, 4096);
        assert!(!m.still(0, 8192, then) && m.still(4096, 4096, then) && !m.good(0, 4096));
        m.none();
        assert!(!m.good(4096, 4096));
    }
}
