//! winmm: waveOut and waveIn, PlaySound, the RIFF files (mmio) and the timers games keep time with.

use std::{collections::VecDeque, sync::{atomic::{AtomicBool, AtomicU32, Ordering::*}, Arc, Condvar, Mutex}, time::{Duration, Instant}};

use super::{format, pulse::{self, tell, Device, Format, Stream}};
use crate::{com::{self, long, place, set_word, word, Low}, facts, k32, old, path, run, win::*};

const BAD_DEVICE: u32 = facts::MMSYSERR_BADDEVICEID;
const BAD_HANDLE: u32 = facts::MMSYSERR_INVALHANDLE;
const NO_DRIVER: u32 = facts::MMSYSERR_NODRIVER;
const NOT_DONE: u32 = facts::MMSYSERR_NOTSUPPORTED;
const BAD_FLAG: u32 = facts::MMSYSERR_INVALFLAG;
const BAD_PARAMETER: u32 = facts::MMSYSERR_INVALPARAM;
const BAD_FORMAT: u32 = facts::WAVERR_BADFORMAT;
const STILL: u32 = facts::WAVERR_STILLPLAYING;
const NOT_PREPARED: u32 = facts::WAVERR_UNPREPARED;

/// A WAVEHDR of the program's: where the sound is, how long, how much was recorded, a word of its own, flags, how often around.
#[derive(Clone, Copy)]
struct Wh(usize);
impl Wh {
    unsafe fn data(self) -> usize { word(self.0) }
    fn four(self, n: usize) -> *mut u32 { (self.0 + long() + n) as *mut u32 }
    unsafe fn len(self) -> usize { *self.four(0) as usize }
    fn recorded(self) -> *mut u32 { self.four(4) }
    fn flags(self) -> *mut u32 { self.four(8 + long()) }
    unsafe fn loops(self) -> u32 { *self.four(12 + long()) }
}
const DONE: u32 = facts::WHDR_DONE;
const PREPARED: u32 = facts::WHDR_PREPARED;
const LOOP: u32 = facts::WHDR_BEGINLOOP;
const LOOP_END: u32 = facts::WHDR_ENDLOOP;
const QUEUED: u32 = facts::WHDR_INQUEUE;

/// How the program wants to hear of it: nothing, a message to a window or a thread, a function, or an event.
#[derive(Clone, Copy)]
struct Tell { how: u32, to: usize, with: usize }
impl Tell {
    unsafe fn say(&self, h: Handle, what: u32, about: usize) {
        match self.how {
            facts::CALLBACK_WINDOW | facts::CALLBACK_THREAD => if let Some(f) = com::function("user32", if self.how == facts::CALLBACK_WINDOW { "PostMessageW" } else { "PostThreadMessageW" }) { let f: extern "win64" fn(usize, u32, usize, usize) -> i32 = std::mem::transmute(f); f(self.to, what, h, about); },
            facts::CALLBACK_FUNCTION => { let f: extern "win64" fn(usize, u32, usize, usize, usize) = std::mem::transmute(self.to); f(h, what, self.with, about, 0) }
            facts::CALLBACK_EVENT => tell(self.to),
            _ => {}
        }
    }
}

/// One block the program gave: where it is, and after how many bytes of the whole it ends, once that's known.
struct Block { at: usize, end: Option<u64> }
#[derive(Default)]
struct Queue { blocks: VecDeque<Block>, next: usize, done: usize, sent: u64, zero: u64, back: Option<(usize, u32)>, paused: bool, over: bool }
struct Line { stream: Stream, q: Mutex<Queue>, more: Condvar, tell: Tell, h: Mutex<Handle>, record: bool, n: u32, volume: AtomicU32 }
unsafe impl Sync for Line {}
unsafe impl Send for Line {}

static LINES: Mutex<Vec<Option<Arc<Line>>>> = Mutex::new(Vec::new());
const FIRST: usize = 0x0070_0010;
fn line(h: Handle, record: bool) -> Option<Arc<Line>> { LINES.lock().unwrap().get(h.checked_sub(FIRST)? / 16)?.clone().filter(|l| l.record == record) }

/// The devices in the order programs count them: the usual one is the first.
fn devices(record: bool) -> Vec<Device> {
    let Some(d) = pulse::server().map(|s| s.devices()) else { return Vec::new() };
    let first = d.usual(record).cloned();
    first.iter().cloned().chain(d.all.into_iter().filter(|x| x.record == record && Some(x) != first.as_ref())).collect()
}

unsafe fn open(out: *mut Handle, id: u32, p: *const u8, to: usize, with: usize, flags: u32, record: bool) -> u32 {
    let all = devices(record);
    let d = if id == u32::MAX { None } else if let Some(d) = all.get(id as usize) { Some(d) } else { return BAD_DEVICE };
    if all.is_empty() { return if id == u32::MAX { NO_DRIVER } else { BAD_DEVICE } }
    if p.is_null() { return BAD_PARAMETER }
    // (old programs leave out how many bytes a frame has)
    let Some(f) = format(p) else { return BAD_FORMAT };
    if flags & facts::WAVE_FORMAT_QUERY != 0 { return 0 }
    if out.is_null() { return BAD_PARAMETER }
    let how = flags & 0x7_0000;
    if !matches!(how, 0 | facts::CALLBACK_WINDOW | facts::CALLBACK_THREAD | facts::CALLBACK_FUNCTION | facts::CALLBACK_EVENT) { return BAD_FLAG }
    let each = f.rate.div_ceil(100);
    let name = d.filter(|_| id != 0).map(|d| d.name.clone());
    let to = if how == facts::CALLBACK_FUNCTION { old::back(to) } else { to };
    let Some(stream) = Stream::new(f, each as usize * if record { 100 } else { 3 }, each, record, false, name) else { return 4 };
    let l = Arc::new(Line { stream, q: Mutex::default(), more: Condvar::new(), tell: Tell { how, to, with }, h: Mutex::new(0), record, n: id, volume: AtomicU32::new(u32::MAX) });
    let h = { let mut a = LINES.lock().unwrap(); let i = a.iter().position(Option::is_none).unwrap_or(a.len()); if i == a.len() { a.push(Some(l.clone())); } else { a[i] = Some(l.clone()); } FIRST + i * 16 };
    *l.h.lock().unwrap() = h;
    *out = h;
    l.tell.say(h, if record { facts::MM_WIM_OPEN } else { facts::MM_WOM_OPEN }, 0);
    let me = Arc::into_raw(l) as usize;
    let work = if record { recording as *const () } else { playing as *const () };
    if run::thread(work as usize, me, 0, |_| {}, |_| {}).is_err() { drop(Arc::from_raw(me as *const Line)); LINES.lock().unwrap()[(h - FIRST) / 16] = None; return 7 }
    0
}

impl Line {
    /// Gives a block back to the program. Nothing is locked: it may give the next one from inside this.
    unsafe fn back(&self, b: usize) {
        let f = Wh(b).flags();
        *f = *f & !QUEUED | DONE;
        self.tell.say(*self.h.lock().unwrap(), if self.record { facts::MM_WIM_DATA } else { facts::MM_WOM_DONE }, b);
    }
    /// Gives the system what it has room for, and says which blocks are finished.
    unsafe fn feed(&self) -> Vec<usize> {
        let mut q = self.q.lock().unwrap();
        let frame = self.stream.format.frame();
        while q.next < q.blocks.len() {
            let (i, h) = (q.next, Wh(q.blocks[q.next].at));
            if *h.flags() & LOOP != 0 && q.back.is_none() && q.done == 0 { q.back = Some((i, h.loops().max(1))); }
            let len = h.len() / frame * frame;
            let b = std::slice::from_raw_parts((h.data() + q.done) as *const u8, len - q.done.min(len));
            let n = if b.is_empty() { 0 } else { self.stream.write(b) * frame };
            q.done += n;
            q.sent += n as u64;
            if q.done < len { break }
            q.done = 0;
            // Around again, or on: whatever was played before this point is finished when it has been heard.
            if *h.flags() & LOOP_END != 0 { if let Some((from, times)) = q.back { if times > 1 { q.back = Some((from, times - 1)); q.next = from; continue } q.back = None; } }
            q.next += 1;
            if q.back.is_none() { let (end, n) = (q.sent, q.next); for b in q.blocks.iter_mut().take(n) { b.end.get_or_insert(end); } }
        }
        let gone = q.sent - (self.stream.waiting() * frame) as u64;
        let heard = self.stream.heard() * frame as u64;
        let mut back = Vec::new();
        // (one that the system has taken is finished as soon as the next one is there, so two small ones are enough; the last is when it was heard)
        while let Some(end) = q.blocks.front().and_then(|b| b.end) {
            if end > gone || q.blocks.len() == 1 && heard + (frame as u64) < end { break }
            back.push(q.blocks.pop_front().map_or(0, |b| b.at));
            q.next -= 1;
            if let Some((from, _)) = &mut q.back { *from -= 1; }
        }
        back
    }
    unsafe fn all_back(&self) -> Vec<usize> { let mut q = self.q.lock().unwrap(); let v = q.blocks.drain(..).map(|b| b.at).collect(); (q.next, q.done, q.back) = (0, 0, None); v }
}

unsafe extern "win64" fn playing(me: usize) -> u32 {
    let l = Arc::from_raw(me as *const Line);
    loop {
        {
            let mut q = l.q.lock().unwrap();
            while !q.over && (q.blocks.is_empty() || q.paused) { q = l.more.wait(q).unwrap(); }
            if q.over { return 0 }
        }
        let back = l.feed();
        { let q = l.q.lock().unwrap(); if !q.paused && !q.over && !l.stream.running() { l.stream.start(); } }
        for b in &back { l.back(*b); }
        let q = l.q.lock().unwrap();
        // (nothing more to play: nothing of ours goes on either, and the last of it is still heard)
        if q.blocks.is_empty() { drop(q); l.stream.stop(); continue }
        if back.is_empty() && !q.over { drop(l.more.wait_timeout(q, Duration::from_millis(4)).unwrap()); }
    }
}

unsafe extern "win64" fn recording(me: usize) -> u32 {
    let l = Arc::from_raw(me as *const Line);
    let frame = l.stream.format.frame();
    loop {
        {
            let mut q = l.q.lock().unwrap();
            while !q.over && (q.blocks.is_empty() || q.paused) { q = l.more.wait(q).unwrap(); }
            if q.over { return 0 }
        }
        l.stream.wait(1, Duration::from_millis(20));
        let full = {
            let mut q = l.q.lock().unwrap();
            let Some(b) = q.blocks.front() else { continue };
            if q.paused { continue }
            let (at, h) = (b.at, Wh(b.at));
            let (data, _, _) = l.stream.read((h.len() - q.done) / frame);
            std::ptr::copy_nonoverlapping(data.as_ptr(), (h.data() + q.done) as *mut u8, data.len());
            q.done += data.len();
            q.sent += data.len() as u64;
            *h.recorded() = q.done as u32;
            (h.len() - q.done < frame).then(|| { q.blocks.pop_front(); q.done = 0; at })
        };
        if let Some(b) = full { l.back(b); }
    }
}

unsafe fn prepare(h: usize, n: u32) -> u32 { if h == 0 || (n as usize) < 24 + long() { return BAD_PARAMETER } let f = Wh(h).flags(); *f = *f & !DONE | PREPARED; 0 }
unsafe fn unprepare(h: usize) -> u32 { if h == 0 { return BAD_PARAMETER } let f = Wh(h).flags(); if *f & QUEUED != 0 { return STILL } *f &= !PREPARED; 0 }
unsafe fn give(l: &Line, h: usize) -> u32 {
    if h == 0 { return BAD_PARAMETER }
    let f = Wh(h).flags();
    if *f & PREPARED == 0 { return NOT_PREPARED }
    if *f & QUEUED != 0 { return STILL }
    *f = *f & !DONE | QUEUED;
    if l.record { *Wh(h).recorded() = 0; }
    l.q.lock().unwrap().blocks.push_back(Block { at: h, end: None });
    l.more.notify_all();
    0
}
unsafe fn shut(h: Handle, record: bool) -> u32 {
    let Some(l) = line(h, record) else { return BAD_HANDLE };
    { let mut q = l.q.lock().unwrap(); if !q.blocks.is_empty() { return STILL } q.over = true; }
    l.more.notify_all();
    LINES.lock().unwrap()[(h - FIRST) / 16] = None;
    l.stream.stop();
    l.tell.say(h, if record { facts::MM_WIM_CLOSE } else { facts::MM_WOM_CLOSE }, 0);
    0
}
unsafe fn position(l: &Line, t: *mut u32) -> u32 {
    if t.is_null() { return BAD_PARAMETER }
    let f = &l.stream.format;
    let (sent, zero) = { let q = l.q.lock().unwrap(); (q.sent / f.frame() as u64, q.zero / f.frame() as u64) };
    let at = if l.record { sent } else { l.stream.heard().saturating_sub(zero) };
    let v = match *t { facts::TIME_MS => at * 1000 / f.rate as u64, facts::TIME_SAMPLES => at, _ => { *t = facts::TIME_BYTES; at * f.frame() as u64 } };
    *t.add(1) = v as u32;
    0
}
/// WAVEOUTCAPS and WAVEINCAPS: the same but for the last word.
unsafe fn about(id: usize, out: *mut u8, n: u32, record: bool, wide: bool) -> u32 {
    let all = devices(record);
    let id = id as u32;
    let d = if id == u32::MAX { all.first() } else { all.get(id as usize) };
    let Some(d) = d else { return if all.is_empty() && id == u32::MAX { NO_DRIVER } else { BAD_DEVICE } };
    if out.is_null() { return BAD_PARAMETER }
    let mut b = vec![0u8; if wide { 84 } else { 52 }];
    (b[0], b[2], b[5]) = (1, 1, 10);
    let name: String = d.says.chars().take(31).collect();
    let after = if wide { for (i, c) in w(&name).iter().take(31).enumerate() { b[8 + i * 2..10 + i * 2].copy_from_slice(&c.to_le_bytes()); } 72 } else { let mut k = name.len().min(31); while !name.is_char_boundary(k) { k -= 1; } b[8..8 + k].copy_from_slice(&name.as_bytes()[..k]); 40 };
    b[after..after + 4].copy_from_slice(&0xf_ffffu32.to_le_bytes());
    b[after + 4] = d.channels;
    if record { b.truncate(after + 8); } else { b[after + 8] = (facts::WAVECAPS_VOLUME | facts::WAVECAPS_LRVOLUME | facts::WAVECAPS_SAMPLEACCURATE) as u8; }
    std::ptr::copy_nonoverlapping(b.as_ptr(), out, b.len().min(n as usize));
    0
}
fn words(e: u32) -> &'static str { match e { 0 => "The specified command was carried out.", 2 => "The specified device identifier is out of range.", 4 => "The specified device is already in use.", 5 => "The specified device handle is invalid.", 6 => "There is no driver installed on your system.", 7 => "Not enough memory available for this task.", 8 => "This function is not supported.", 10 => "An invalid flag was passed to a system function.", 11 => "An invalid parameter was passed to a system function.", 32 => "The specified format is not supported or cannot be translated.", 33 => "Cannot perform this operation while media data is still playing.", 34 => "The wave header was not prepared.", _ => "There was an error in the sound system." } }

// ---- PlaySound
/// What's in a .wav: how it's written, and the samples.
pub fn wav(b: &[u8]) -> Option<(Format, &[u8])> {
    let four = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" { return None }
    let (mut at, mut f) = (12, None);
    loop {
        let (id, len) = (b.get(at..at + 4)?, four(at + 4)?);
        let d = &b[at + 8..(at + 8).checked_add(len)?.min(b.len())];
        match id {
            b"fmt " if d.len() >= 16 => { let mut k = d.to_vec(); k.resize(40.max(k.len()), 0); f = Some(unsafe { format(k.as_ptr()) }?); }
            b"data" => { let f = f?; return Some((f, &d[..d.len() / f.frame() * f.frame()])) }
            _ => {}
        }
        at = (at + 8).checked_add(len)?.checked_add(len & 1)?;
    }
}
/// The one that plays now, and how it's told to stop.
static NOW: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
fn sound(data: &[u8], again: bool, stop: &AtomicBool) -> bool {
    let Some((f, d)) = wav(data) else { return false };
    let Some(s) = Stream::new(f, f.rate as usize / 10, f.rate.div_ceil(100), false, false, None) else { return false };
    let (mut at, mut all) = (0, 0u64);
    while !stop.load(SeqCst) {
        let n = s.write(&d[at..]);
        at += n * f.frame();
        all += n as u64;
        s.start();
        if at >= d.len() { if again && !d.is_empty() { at = 0; continue } break }
        s.wait(f.rate as usize / 20, Duration::from_millis(50));
    }
    let until = Instant::now() + Duration::from_millis(1000);
    while !stop.load(SeqCst) && s.heard() < all && Instant::now() < until { std::thread::sleep(Duration::from_millis(5)); }
    if stop.load(SeqCst) { s.stop(); s.reset(); }
    true
}
unsafe fn resource(name: *const u16, m: usize) -> Option<Vec<u8>> {
    let f = |n: &str| com::function("kernel32", n);
    let (find, load, lock, size) = (f("FindResourceW")?, f("LoadResource")?, f("LockResource")?, f("SizeofResource")?);
    let find: extern "win64" fn(usize, *const u16, *const u16) -> usize = std::mem::transmute(find);
    let two = |a: usize| std::mem::transmute::<usize, extern "win64" fn(usize, usize) -> usize>(a);
    let lock: extern "win64" fn(usize) -> usize = std::mem::transmute(lock);
    let m = if m == 0 { k32::GetModuleHandleW(std::ptr::null()) } else { m };
    let kind = com::Low::text("WAVE");
    let r = find(m, name, kind.at() as _);
    if r == 0 { return None }
    let (n, p) = (two(size)(m, r) as u32 as usize, lock(two(load)(m, r)));
    (p != 0).then(|| std::slice::from_raw_parts(p as *const u8, n).to_vec())
}
unsafe fn play(name: *const u16, m: usize, flags: u32) -> i32 {
    if flags & facts::SND_NOSTOP != 0 && !name.is_null() && NOW.lock().unwrap().is_some() { return 0 }
    if let Some(n) = NOW.lock().unwrap().take() { n.store(true, SeqCst); }
    if name.is_null() || flags & facts::SND_PURGE != 0 { return 1 }
    let data = if flags & facts::SND_RESOURCE == facts::SND_RESOURCE { resource(name, m) }
        else if flags & facts::SND_MEMORY != 0 { let b = name as *const u8; let n = (b.add(4) as *const u32).read_unaligned() as usize; (std::slice::from_raw_parts(b, 4) == b"RIFF").then(|| std::slice::from_raw_parts(b, n.saturating_add(8)).to_vec()) }
        // (the system's own sounds by name are the desktop's business: it has its own)
        else if flags & facts::SND_ALIAS != 0 { None }
        else { let t = wide(name); [t.clone(), format!("{t}.wav"), format!("C:\\Windows\\Media\\{t}"), format!("C:\\Windows\\Media\\{t}.wav")].iter().find_map(|t| std::fs::read(path::real(t)).ok()) };
    let Some(data) = data else { return 0 };
    if wav(&data).is_none() || pulse::server().is_none() { return 0 }
    let stop = Arc::new(AtomicBool::new(false));
    *NOW.lock().unwrap() = Some(stop.clone());
    let all = move || { let r = sound(&data, flags & (facts::SND_ASYNC | facts::SND_LOOP) == facts::SND_ASYNC | facts::SND_LOOP, &stop); let mut n = NOW.lock().unwrap(); if n.as_ref().is_some_and(|n| Arc::ptr_eq(n, &stop)) { *n = None; } r };
    if flags & facts::SND_ASYNC != 0 { std::thread::spawn(all); 1 } else { all() as i32 }
}

// ---- RIFF files. They're read whole: what programs read this way is small.
struct Riff { b: Low, n: usize, at: usize }
impl Riff { fn all(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.b.at() as *const u8, self.n) } } }
static RIFFS: Mutex<Vec<Option<Box<Riff>>>> = Mutex::new(Vec::new());
unsafe fn riff<R>(h: Handle, no: R, f: impl FnOnce(&mut Riff) -> R) -> R { match RIFFS.lock().unwrap().get_mut((h / 16).wrapping_sub(1)) { Some(Some(r)) => f(r), _ => no } }
#[repr(C)]
pub struct Chunk { id: u32, size: u32, kind: u32, data: u32, flags: u32 }
/// Where a part of the program's MMIOINFO is.
fn part(i: usize, p: &str) -> usize { i + place("MMIOINFO", p) }
unsafe fn info(i: usize, p: &str) -> usize { if long() == 4 { word(part(i, p)) } else { (part(i, p) as *const usize).read_unaligned() } }
unsafe fn set_info(i: usize, p: &str, v: usize) { if long() == 4 { set_word(part(i, p), v) } else { (part(i, p) as *mut usize).write_unaligned(v) } }
unsafe fn open_riff(name: String, i: usize, flags: u32) -> Handle {
    let mem = u32::from_le_bytes(*b"MEM ");
    let b = if name.is_empty() && i != 0 && *(part(i, "fccIOProc") as *const u32) == mem && info(i, "pchBuffer") != 0 { Some(std::slice::from_raw_parts(info(i, "pchBuffer") as *const u8, (*(part(i, "cchBuffer") as *const i32)).max(0) as usize).to_vec()) }
        // (only reading: what programs write this way they write with another function too)
        else if flags & (facts::MMIO_WRITE | facts::MMIO_READWRITE | facts::MMIO_CREATE) != 0 { None } else { std::fs::read(path::real(&name)).ok() };
    let Some(b) = b else { if i != 0 { (part(i, "wErrorRet") as *mut u32).write_unaligned(facts::MMIOERR_FILENOTFOUND); } return 0 };
    let mut r = RIFFS.lock().unwrap();
    r.push(Some(Box::new(Riff { b: Low::bytes(&b), n: b.len(), at: 0 })));
    r.len() * 16
}

// ---- timers
struct Timer { id: u32, off: Arc<(Mutex<bool>, Condvar)> }
static TIMERS: Mutex<Vec<Timer>> = Mutex::new(Vec::new());
struct Beat { id: u32, every: Duration, again: bool, how: u32, f: usize, with: usize, off: Arc<(Mutex<bool>, Condvar)> }
unsafe extern "win64" fn beating(b: usize) -> u32 {
    let b = Box::from_raw(b as *mut Beat);
    let mut next = Instant::now() + b.every;
    loop {
        {
            let mut off = b.off.0.lock().unwrap();
            loop {
                if *off { return 0 }
                let left = next.saturating_duration_since(Instant::now());
                if left.is_zero() { break }
                off = b.off.1.wait_timeout(off, left).unwrap().0;
            }
        }
        match b.how {
            facts::TIME_CALLBACK_EVENT_SET => tell(b.f),
            facts::TIME_CALLBACK_EVENT_PULSE => { crate::sync::SetEvent(b.f); std::thread::yield_now(); crate::sync::ResetEvent(b.f); }
            _ => { let f: extern "win64" fn(u32, u32, usize, usize, usize) = std::mem::transmute(b.f); f(b.id, 0, b.with, 0, 0) }
        }
        if !b.again { TIMERS.lock().unwrap().retain(|t| t.id != b.id); return 0 }
        next += b.every;
        if next + Duration::from_secs(1) < Instant::now() { next = Instant::now(); }
    }
}

win! {
    fn waveOutGetNumDevs() -> u32 { devices(false).len() as u32 }
    fn waveOutGetDevCapsW(id: usize, out: *mut u8, n: u32) -> u32 { about(id, out, n, false, true) }
    fn waveOutGetDevCapsA(id: usize, out: *mut u8, n: u32) -> u32 { about(id, out, n, false, false) }
    fn waveOutOpen(out: *mut Handle, id: u32, p: *const u8, to: usize, with: usize, flags: u32) -> u32 { open(out, id, p, to, with, flags, false) }
    fn waveOutClose(h: Handle) -> u32 { shut(h, false) }
    fn waveOutPrepareHeader(h: Handle, b: usize, n: u32) -> u32 { if line(h, false).is_none() { BAD_HANDLE } else { prepare(b, n) } }
    fn waveOutUnprepareHeader(h: Handle, b: usize, n: u32) -> u32 { if line(h, false).is_none() { BAD_HANDLE } else { unprepare(b) } }
    fn waveOutWrite(h: Handle, b: usize, n: u32) -> u32 { match line(h, false) { Some(l) => give(&l, b), None => BAD_HANDLE } }
    fn waveOutPause(h: Handle) -> u32 { let Some(l) = line(h, false) else { return BAD_HANDLE }; l.q.lock().unwrap().paused = true; l.stream.stop(); 0 }
    fn waveOutRestart(h: Handle) -> u32 { let Some(l) = line(h, false) else { return BAD_HANDLE }; l.q.lock().unwrap().paused = false; l.more.notify_all(); 0 }
    fn waveOutReset(h: Handle) -> u32 {
        let Some(l) = line(h, false) else { return BAD_HANDLE };
        let back = l.all_back();
        // (many programs do this when all was played: then there's nothing to cut off)
        if !back.is_empty() { l.stream.stop(); }
        let cut = !back.is_empty();
        if cut { l.stream.reset(); }
        { let mut q = l.q.lock().unwrap(); q.paused = false; if cut { (q.sent, q.zero) = (0, 0); } else { q.zero = q.sent; } }
        for b in back { l.back(b); }
        0
    }
    fn waveOutBreakLoop(h: Handle) -> u32 { let Some(l) = line(h, false) else { return BAD_HANDLE }; if let Some(b) = &mut l.q.lock().unwrap().back { b.1 = 1; } 0 }
    fn waveOutGetPosition(h: Handle, t: *mut u32, n: u32) -> u32 { match line(h, false) { Some(l) => position(&l, t), None => BAD_HANDLE } }
    fn waveOutGetVolume(h: Handle, v: *mut u32) -> u32 { if v.is_null() { return BAD_PARAMETER } *v = match line(h, false) { Some(l) => l.volume.load(SeqCst), None => match pulse::server() { Some(s) => { let x = (s.session().0 * 65535.0) as u32; x << 16 | x } None => return NO_DRIVER } }; 0 }
    fn waveOutSetVolume(h: Handle, v: u32) -> u32 {
        let (a, b) = ((v & 0xffff) as f32 / 65535.0, (v >> 16) as f32 / 65535.0);
        match line(h, false) {
            Some(l) => { l.volume.store(v, SeqCst); let n = l.stream.format.channels as usize; let g: Vec<f32> = (0..n).map(|i| if n > 1 && i % 2 == 1 { b } else { a }).collect(); l.stream.set_gains(&g); }
            // (said of the device, it means the program's own loudness, as on Windows since Vista)
            None => match pulse::server() { Some(s) => s.set_session(Some(a.max(b)), None), None => return NO_DRIVER },
        }
        0
    }
    fn waveOutGetID(h: Handle, id: *mut u32) -> u32 { match line(h, false) { Some(l) => { *id = l.n; 0 } None => BAD_HANDLE } }
    fn waveOutGetPitch(h: Handle, v: *mut u32) -> u32 { NOT_DONE }
    fn waveOutSetPitch(h: Handle, v: u32) -> u32 { NOT_DONE }
    fn waveOutGetPlaybackRate(h: Handle, v: *mut u32) -> u32 { NOT_DONE }
    fn waveOutSetPlaybackRate(h: Handle, v: u32) -> u32 { NOT_DONE }
    fn waveOutMessage(h: Handle, m: u32, a: usize, b: usize) -> u32 { NOT_DONE }
    fn waveOutGetErrorTextW(e: u32, to: *mut u16, n: u32) -> u32 { put(&w(words(e)), to, n as usize); 0 }
    fn waveOutGetErrorTextA(e: u32, to: *mut u8, n: u32) -> u32 { put(words(e).as_bytes(), to, n as usize); 0 }

    fn waveInGetNumDevs() -> u32 { devices(true).len() as u32 }
    fn waveInGetDevCapsW(id: usize, out: *mut u8, n: u32) -> u32 { about(id, out, n, true, true) }
    fn waveInGetDevCapsA(id: usize, out: *mut u8, n: u32) -> u32 { about(id, out, n, true, false) }
    fn waveInOpen(out: *mut Handle, id: u32, p: *const u8, to: usize, with: usize, flags: u32) -> u32 { let r = open(out, id, p, to, with, flags, true); if r == 0 && flags & 1 == 0 { if let Some(l) = line(*out, true) { l.q.lock().unwrap().paused = true; } } r }
    fn waveInClose(h: Handle) -> u32 { shut(h, true) }
    fn waveInPrepareHeader(h: Handle, b: usize, n: u32) -> u32 { if line(h, true).is_none() { BAD_HANDLE } else { prepare(b, n) } }
    fn waveInUnprepareHeader(h: Handle, b: usize, n: u32) -> u32 { if line(h, true).is_none() { BAD_HANDLE } else { unprepare(b) } }
    fn waveInAddBuffer(h: Handle, b: usize, n: u32) -> u32 { match line(h, true) { Some(l) => give(&l, b), None => BAD_HANDLE } }
    fn waveInStart(h: Handle) -> u32 { let Some(l) = line(h, true) else { return BAD_HANDLE }; l.stream.start(); l.q.lock().unwrap().paused = false; l.more.notify_all(); 0 }
    fn waveInStop(h: Handle) -> u32 {
        let Some(l) = line(h, true) else { return BAD_HANDLE };
        l.stream.stop();
        // (the one that was being filled comes back with what's in it)
        let b = { let mut q = l.q.lock().unwrap(); q.paused = true; if q.done > 0 { q.done = 0; q.blocks.pop_front() } else { None } };
        if let Some(b) = b { l.back(b.at); }
        0
    }
    fn waveInReset(h: Handle) -> u32 { let Some(l) = line(h, true) else { return BAD_HANDLE }; l.stream.stop(); l.q.lock().unwrap().paused = true; for b in l.all_back() { l.back(b); } l.stream.reset(); l.q.lock().unwrap().sent = 0; 0 }
    fn waveInGetPosition(h: Handle, t: *mut u32, n: u32) -> u32 { match line(h, true) { Some(l) => position(&l, t), None => BAD_HANDLE } }
    fn waveInGetID(h: Handle, id: *mut u32) -> u32 { match line(h, true) { Some(l) => { *id = l.n; 0 } None => BAD_HANDLE } }
    fn waveInMessage(h: Handle, m: u32, a: usize, b: usize) -> u32 { NOT_DONE }
    fn waveInGetErrorTextW(e: u32, to: *mut u16, n: u32) -> u32 { put(&w(words(e)), to, n as usize); 0 }
    fn waveInGetErrorTextA(e: u32, to: *mut u8, n: u32) -> u32 { put(words(e).as_bytes(), to, n as usize); 0 }

    // (none of these are on a PC of today: programs ask how many there are first)
    fn midiOutGetNumDevs() -> u32 { 0 }
    fn midiInGetNumDevs() -> u32 { 0 }
    fn mixerGetNumDevs() -> u32 { 0 }
    fn auxGetNumDevs() -> u32 { 0 }

    fn PlaySoundW(name: *const u16, m: usize, flags: u32) -> i32 { play(name, m, flags) }
    fn PlaySoundA(name: *const u8, m: usize, flags: u32) -> i32 { if name.is_null() || flags & 4 != 0 && (flags & 0x4_0000 == 0 || (name as usize) < 65536) { return play(name as _, m, flags) } let mut t = w(&narrow(name)); t.push(0); play(t.as_ptr(), m, flags) }
    fn sndPlaySoundW(name: *const u16, flags: u32) -> i32 { play(name, 0, flags) }
    fn sndPlaySoundA(name: *const u8, flags: u32) -> i32 { PlaySoundA(name, 0, flags) }

    fn mmioOpenW(name: *const u16, i: usize, flags: u32) -> Handle { open_riff(wide(name), i, flags) }
    fn mmioOpenA(name: *const u8, i: usize, flags: u32) -> Handle { open_riff(narrow(name), i, flags) }
    fn mmioClose(h: Handle, flags: u32) -> u32 { match RIFFS.lock().unwrap().get_mut((h / 16).wrapping_sub(1)).and_then(Option::take) { Some(_) => 0, None => BAD_HANDLE } }
    fn mmioRead(h: Handle, to: *mut u8, n: i32) -> i32 { riff(h, -1, |r| { let k = (n.max(0) as usize).min(r.n - r.at); std::ptr::copy_nonoverlapping(r.all()[r.at..].as_ptr(), to, k); r.at += k; k as i32 }) }
    fn mmioSeek(h: Handle, by: i32, from: i32) -> i32 { riff(h, -1, |r| { let b = match from { 0 => 0, 1 => r.at as i64, _ => r.n as i64 } + by as i64; if b < 0 || b > r.n as i64 { return -1 } r.at = b as usize; b as i32 }) }
    fn mmioDescend(h: Handle, c: *mut Chunk, parent: *const Chunk, flags: u32) -> u32 {
        riff(h, BAD_HANDLE, |r| {
            let want = match flags & 0x70 { facts::MMIO_FINDRIFF => Some((u32::from_le_bytes(*b"RIFF"), (*c).kind)), facts::MMIO_FINDLIST => Some((u32::from_le_bytes(*b"LIST"), (*c).kind)), facts::MMIO_FINDCHUNK => Some(((*c).id, 0)), _ => None };
            let end = if parent.is_null() { r.n } else { ((*parent).data as usize + (*parent).size as usize).min(r.n) };
            let b = std::slice::from_raw_parts(r.b.at() as *const u8, r.n);
            let four = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
            while r.at + 8 <= end {
                let (Some(id), Some(size)) = (four(r.at), four(r.at + 4)) else { break };
                let data = r.at + 8;
                let kind = if id == u32::from_le_bytes(*b"RIFF") || id == u32::from_le_bytes(*b"LIST") { four(data).unwrap_or(0) } else { 0 };
                if want.is_none_or(|w| w.0 == id && (w.1 == 0 || w.1 == kind)) { *c = Chunk { id, size, kind, data: data as u32, flags: 0 }; r.at = data + if kind != 0 { 4 } else { 0 }; return 0 }
                r.at = (data + size as usize + (size & 1) as usize).min(r.n);
            }
            facts::MMIOERR_CHUNKNOTFOUND
        })
    }
    fn mmioAscend(h: Handle, c: *const Chunk, flags: u32) -> u32 { riff(h, BAD_HANDLE, |r| { let s = (*c).size as usize; r.at = ((*c).data as usize + s + (s & 1)).min(r.n); 0 }) }
    fn mmioGetInfo(h: Handle, i: usize, flags: u32) -> u32 {
        riff(h, BAD_HANDLE, |r| {
            let b = r.b.at();
            std::ptr::write_bytes(i as *mut u8, 0, part(0, "hmmio") + long());
            (part(i, "cchBuffer") as *mut u32).write_unaligned(r.n as u32);
            for (p, v) in [("pchBuffer", b), ("pchNext", b + r.at), ("pchEndRead", b + r.n), ("pchEndWrite", b + r.n), ("hmmio", h)] { set_info(i, p, v); }
            0
        })
    }
    fn mmioSetInfo(h: Handle, i: usize, flags: u32) -> u32 { riff(h, BAD_HANDLE, |r| { let at = info(i, "pchNext").wrapping_sub(r.b.at()); if at > r.n { return BAD_PARAMETER } r.at = at; 0 }) }
    fn mmioAdvance(h: Handle, i: usize, flags: u32) -> u32 { if flags & 1 != 0 { return facts::MMIOERR_CANNOTWRITE } 0 }
    fn mmioStringToFOURCCA(t: *const u8, flags: u32) -> u32 { let mut b = [b' '; 4]; for (a, c) in b.iter_mut().zip(narrow(t).bytes()) { *a = if flags & facts::MMIO_TOUPPER != 0 { c.to_ascii_uppercase() } else { c }; } u32::from_le_bytes(b) }
    fn mmioStringToFOURCCW(t: *const u16, flags: u32) -> u32 { let mut b = [b' '; 4]; for (a, c) in b.iter_mut().zip(wide(t).bytes()) { *a = if flags & facts::MMIO_TOUPPER != 0 { c.to_ascii_uppercase() } else { c }; } u32::from_le_bytes(b) }

    fn timeGetTime() -> u32 { k32::GetTickCount() }
    fn timeGetSystemTime(t: *mut u32, n: u32) -> u32 { *t = 1; *t.add(1) = k32::GetTickCount(); 0 }
    fn timeGetDevCaps(c: *mut [u32; 2], n: u32) -> u32 { if c.is_null() { return facts::TIMERR_NOCANDO } *c = [1, 1_000_000]; 0 }
    // (time here is always as fine as they can ask for)
    fn timeBeginPeriod(ms: u32) -> u32 { if ms == 0 { facts::TIMERR_NOCANDO } else { 0 } }
    fn timeEndPeriod(ms: u32) -> u32 { if ms == 0 { facts::TIMERR_NOCANDO } else { 0 } }
    fn timeSetEvent(ms: u32, fine: u32, f: usize, with: usize, flags: u32) -> u32 {
        static NEXT: AtomicU32 = AtomicU32::new(0x10);
        if ms == 0 || f == 0 { return 0 }
        let id = NEXT.fetch_add(1, SeqCst);
        let off = Arc::new((Mutex::new(false), Condvar::new()));
        let b = Box::into_raw(Box::new(Beat { id, every: Duration::from_millis(ms as u64), again: flags & facts::TIME_PERIODIC != 0, how: flags & 0x30, f: if flags & 0x30 == 0 { old::back(f) } else { f }, with, off: off.clone() })) as usize;
        TIMERS.lock().unwrap().push(Timer { id, off });
        if run::thread(beating as *const () as usize, b, 0, |_| {}, |_| {}).is_err() { TIMERS.lock().unwrap().retain(|t| t.id != id); drop(Box::from_raw(b as *mut Beat)); return 0 }
        id
    }
    fn timeKillEvent(id: u32) -> u32 {
        let t = { let mut t = TIMERS.lock().unwrap(); t.iter().position(|t| t.id == id).map(|i| t.remove(i)) };
        match t { Some(t) => { *t.off.0.lock().unwrap() = true; t.off.1.notify_all(); 0 } None => facts::TIMERR_NOCANDO }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_is_read_and_a_damaged_one_never_goes_past_its_end() {
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0LIST\x03\0\0\0abc\0data\x09\0\0\0123456789".to_vec();
        let (f, d) = wav(&b).unwrap();
        assert_eq!((f.rate, f.channels, d), (44100, 2, &b"12345678"[..]));
        for n in 0..b.len() { let _ = wav(&b[..n]); }
        b[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(wav(&b).is_none());
    }
}
