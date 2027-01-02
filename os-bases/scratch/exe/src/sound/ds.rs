//! DirectSound 8: every sound a game has lies in its own round buffer, and we mix those that play into one stream.

use std::{f32::consts::PI, sync::{atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*}, Arc, Condvar, Mutex, OnceLock, Weak}, time::Duration};

use super::{format, id_of, pulse::{self, tell, Device, Format, Kind, Stream}, written};
use crate::{com::*, facts, k32, win::*};

// DirectSound's own errors, as Microsoft's own dsound.h numbers them (README: "Where the facts come from").
const NO_CONTROL: Hr = bad(0x8878_001e);
const NOT_THIS: Hr = bad(0x8878_0032);
const LEVEL: Hr = bad(0x8878_0046);
const BAD_FORMAT: Hr = bad(0x8878_0064);
const NO_DRIVER: Hr = bad(0x8878_0078);
const ALREADY: Hr = bad(0x8878_0082);
const NOT_BEGUN: Hr = bad(0x8878_00aa);

const SOUND: [Guid; 2] = [facts::IID_IDirectSound, facts::IID_IDirectSound8];
const RECORD: Guid = facts::IID_IDirectSoundCapture;
pub fn class(c: &Guid) -> Option<Maker> {
    unsafe fn sound(iid: *const Guid, out: *mut usize) -> Hr { hand(Sounds { card: OnceLock::new(), level: AtomicU32::new(1) }, [&SOUNDS], iid, out) }
    unsafe fn record(iid: *const Guid, out: *mut usize) -> Hr { hand(Recorder { device: OnceLock::new() }, [&RECORDER], iid, out) }
    const PLAY: [Guid; 2] = [facts::CLSID_DirectSound, facts::CLSID_DirectSound8];
    const TAKE: [Guid; 2] = [facts::CLSID_DirectSoundCapture, facts::CLSID_DirectSoundCapture8];
    if PLAY.contains(c) { Some(sound) } else if TAKE.contains(c) { Some(record) } else { None }
}
/// Asked of a device itself (IMMDevice::Activate).
pub unsafe fn on_device(d: &Device, iid: *const Guid, out: *mut usize) -> Option<Hr> {
    if SOUND.contains(&*iid) && !d.record { return Some(begin(&id_of(&d.name), iid, out)) }
    None
}

/// The device an id means: nothing for the usual one.
unsafe fn device(g: *const Guid, record: bool) -> Result<Option<String>, Hr> {
    let Some(s) = pulse::server() else { return Err(NO_DRIVER) };
    let d = s.devices();
    if d.usual(record).is_none() { return Err(NO_DRIVER) }
    if g.is_null() || *g == Guid::default() || ((*g).0 & !3 == 0xdef0_0000 && (*g).1 == 0x9c6d) { return Ok(None) }
    d.all.iter().find(|x| x.record == record && id_of(&x.name) == *g).map(|x| Some(x.name.clone())).ok_or(NO_DRIVER)
}
unsafe fn begin(g: *const Guid, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() { return ARGUMENT }
    *out = 0;
    let d = match device(g, false) { Ok(d) => d, Err(e) => return e };
    let card = OnceLock::new();
    let _ = card.set(Card::new(d));
    hand(Sounds { card, level: AtomicU32::new(1) }, [&SOUNDS], iid, out)
}

// The flags written as numbers below are Microsoft's.
const _: () = {
    use facts::*;
    assert!(DSBCAPS_PRIMARYBUFFER == 1 && DSBCAPS_LOCHARDWARE == 4 && DSBCAPS_LOCSOFTWARE == 8 && DSBCAPS_CTRL3D == 0x10 && DSBCAPS_CTRLFREQUENCY == 0x20 && DSBCAPS_CTRLPAN == 0x40 && DSBCAPS_CTRLVOLUME == 0x80 && DSBCAPS_CTRLPOSITIONNOTIFY == 0x100 && DSBCAPS_CTRLFX == 0x200 && DSBCAPS_MUTE3DATMAXDISTANCE == 0x2_0000);
    assert!(DSBSTATUS_PLAYING == 1 && DSBSTATUS_LOOPING == 4 && DSBPLAY_LOOPING == 1 && DSBLOCK_FROMWRITECURSOR == 1 && DSBLOCK_ENTIREBUFFER == 2 && DSBPN_OFFSETSTOP == u32::MAX && DS3DMODE_HEADRELATIVE == 1 && DS3DMODE_DISABLE == 2);
    assert!(DSCBLOCK_ENTIREBUFFER == 1 && DSCBSTART_LOOPING == 1 && DSCBSTATUS_CAPTURING == 1 && DSCBSTATUS_LOOPING == 2 && DSBFREQUENCY_MIN == 100 && DSBFREQUENCY_MAX == 200_000 && DSBVOLUME_MIN as i32 == -10000 && DSBPAN_RIGHT == 10000);
};

// ---- mixing
/// A sound's samples: shared by the copies a game makes of it.
struct Memory { at: usize, len: usize }
impl Drop for Memory { fn drop(&mut self) { unsafe { k32::HeapFree(k32::HEAP, 0, self.at); } } }

type V3 = [f32; 3];
#[repr(C)]
#[derive(Clone, Copy)]
struct Three { size: u32, place: V3, speed: V3, inside: u32, outside: u32, front: V3, outside_volume: i32, least: f32, most: f32, mode: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Ear { size: u32, place: V3, speed: V3, front: V3, top: V3, distance: f32, rolloff: f32, doppler: f32 }
const THREE: Three = Three { size: 64, place: [0.0; 3], speed: [0.0; 3], inside: 360, outside: 360, front: [0.0, 0.0, 1.0], outside_volume: 0, least: 1.0, most: 1e9, mode: 0 };
const EAR: Ear = Ear { size: 64, place: [0.0; 3], speed: [0.0; 3], front: [0.0, 0.0, 1.0], top: [0.0, 1.0, 0.0], distance: 1.0, rolloff: 1.0, doppler: 1.0 };
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn less(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn unit(a: V3) -> V3 { let n = dot(a, a).sqrt(); if n < 1e-9 { [0.0; 3] } else { [a[0] / n, a[1] / n, a[2] / n] } }

/// How loud a sound in space is on the left, on the right and behind, and how much faster or slower it goes.
fn in_space(t: &Three, e: &Ear, silent_far: bool) -> ([f32; 2], f32, f32) {
    if t.mode == 2 { return ([1.0; 2], 0.0, 1.0) }
    let (front, top) = (unit(e.front), unit(e.top));
    let right = cross(top, front);
    let world = less(t.place, e.place);
    let at = if t.mode == 1 { t.place } else { [dot(world, right), dot(world, top), dot(world, front)] };
    let far = dot(at, at).sqrt();
    let (least, most) = (t.least.max(1e-6), t.most.max(t.least));
    let mut loud = if silent_far && far >= most { 0.0 } else { least / (least + e.rolloff.max(0.0) * (far.clamp(least, most) - least)) };
    let to_ear = unit([-world[0], -world[1], -world[2]]);
    if t.outside < 360 || t.inside < 360 {
        let angle = dot(unit(t.front), to_ear).clamp(-1.0, 1.0).acos() * 360.0 / PI;      // (the whole cone's, so twice the one from its middle)
        let (a, b) = (t.inside as f32, t.outside.max(t.inside) as f32);
        let out = amount(t.outside_volume);
        loud *= if angle <= a { 1.0 } else if angle >= b { out } else { 1.0 + (out - 1.0) * (angle - a) / (b - a) };
    }
    let (x, z) = if far < 1e-6 { (0.0, 1.0) } else { (at[0] / far, at[2] / far) };
    let side = |x: f32| (((x + 1.0) * PI / 4.0).sin() * std::f32::consts::SQRT_2).min(1.0);
    let c = 343.3 / e.distance.max(1e-6);
    let pitch = if t.mode == 1 || e.doppler <= 0.0 { 1.0 } else { ((c - e.doppler * dot(e.speed, to_ear)) / (c - e.doppler * dot(t.speed, to_ear)).max(1e-3)).clamp(0.25, 4.0) };
    ([side(-x) * loud, side(x) * loud], (-z).max(0.0), pitch)
}
/// Hundredths of a decibel as an amount.
fn amount(v: i32) -> f32 { if v <= -10000 { 0.0 } else { 10f32.powf(v.min(0) as f32 / 2000.0) } }

/// A place in a sound the program wants to hear of (the last number there is: its end), and the event for it.
#[derive(Clone, Copy)]
struct Mark(u32, Handle);
unsafe fn marks(n: u32, p: *const u8) -> Vec<Mark> { (0..n as usize).map(|i| { let a = p as usize + i * 2 * long(); Mark(*(a as *const u32), word(a + long())) }).collect() }
struct State { plays: bool, again: bool, at: f64, since: f64, speed: f64, rate: u32, volume: i32, pan: i32, three: Three, marks: Vec<Mark>, ends: Option<u64> }
struct Sound { card: Arc<Card>, memory: Arc<Memory>, format: Mutex<Format>, flags: u32, first: bool, st: Mutex<State> }

struct Card { device: Option<String>, out: OnceLock<Option<Stream>>, all: Mutex<Vec<Weak<Sound>>>, rang: Mutex<u64>, more: Condvar, ear: Mutex<Ear>, volume: AtomicU32, pan: AtomicU32, over: AtomicBool, mixed: Mutex<u64>, due: Mutex<Vec<(u64, Handle)>>, speakers: AtomicU32, threads: AtomicUsize }

impl Card {
    fn new(device: Option<String>) -> Arc<Card> { Arc::new(Card { device, out: OnceLock::new(), all: Mutex::default(), rang: Mutex::new(0), more: Condvar::new(), ear: Mutex::new(EAR), volume: AtomicU32::new(0), pan: AtomicU32::new(0), over: AtomicBool::new(false), mixed: Mutex::new(0), due: Mutex::default(), speakers: AtomicU32::new(0), threads: AtomicUsize::new(0) }) }
    fn about(&self) -> Option<Device> { let d = pulse::server()?.devices(); match &self.device { Some(n) => d.all.into_iter().find(|x| x.name == *n), None => d.usual(false).cloned() } }
    fn stream(&self) -> Option<&Stream> {
        self.out.get_or_init(|| {
            let d = self.about()?;
            let f = Format { kind: Kind::F32, rate: d.rate.clamp(22050, 192_000), channels: match d.channels { 0 | 1 => 1, 2..=5 => 2, 6 | 7 => 6, _ => 8 }, mask: 0 };
            let each = f.rate.div_ceil(100);
            Stream::new(f, each as usize * 3, each, false, false, self.device.clone())
        }).as_ref()
    }
    /// Mixes as long as something plays, and sleeps when nothing does.
    fn run(self: Arc<Card>) {
        let Some(s) = self.stream() else { return };
        let (rate, n, each) = (s.format.rate, s.format.channels as usize, s.format.rate.div_ceil(100) as usize);
        let (mut room, mut b) = (vec![0f32; each * n], Vec::with_capacity(each * n * 4));
        loop {
            let playing: Vec<Arc<Sound>> = loop {
                let seen = *self.rang.lock().unwrap();
                if self.over.load(SeqCst) { return }
                // (a sound that goes while we look at it says so itself: nothing may be locked then)
                let all: Vec<Arc<Sound>> = { let mut a = self.all.lock().unwrap(); a.retain(|w| w.strong_count() > 0); a.iter().filter_map(Weak::upgrade).collect() };
                let p: Vec<_> = all.into_iter().filter(|s| s.st.lock().unwrap().plays).collect();
                let heard = s.heard();
                self.due.lock().unwrap().retain(|d| d.0 > heard || { tell(d.1); false });
                if !p.is_empty() { break p }
                // Nothing plays any more: first all of it is heard, then it's quiet here.
                if s.running() && (s.waiting() > 0 || heard < *self.mixed.lock().unwrap() || !self.due.lock().unwrap().is_empty()) { std::thread::sleep(Duration::from_millis(3)); continue }
                s.stop();
                let mut n = self.rang.lock().unwrap();
                while *n == seen { n = self.more.wait(n).unwrap(); }
            };
            s.start();
            // (only when all we gave is on its way: the less lies here, the sooner a sound is heard)
            if !s.wait(1, Duration::from_millis(4)) { continue }
            room.fill(0.0);
            {
                let ear = *self.ear.lock().unwrap();
                let mut mixed = self.mixed.lock().unwrap();
                for p in &playing { p.add(&mut room, n, rate, &ear, *mixed); }
                *mixed += each as u64;
            }
            let (v, pan) = (amount(self.volume.load(SeqCst) as i32), self.pan.load(SeqCst) as i32);
            let sides = [v * amount(-pan.max(0)), v * amount(pan.min(0))];
            b.clear();
            for (i, x) in room.iter().enumerate() { b.extend((x * sides[if n > 1 { i % n & 1 } else { 0 }]).clamp(-1.0, 1.0).to_le_bytes()); }
            s.write(&b);
        }
    }
    fn go(self: &Arc<Card>) -> bool {
        if self.stream().is_none() { return false }
        if self.threads.swap(1, SeqCst) == 0 { let me = self.clone(); let _ = std::thread::Builder::new().name("DirectSound".into()).spawn(move || me.run()); }
        self.ring();
        true
    }
    fn ring(&self) { *self.rang.lock().unwrap() += 1; self.more.notify_all(); }
    fn left(self: &Arc<Card>) { if Arc::strong_count(self) <= 2 && self.threads.load(SeqCst) > 0 { self.over.store(true, SeqCst); self.ring(); } }
}

unsafe fn sample(kind: Kind, p: usize) -> f32 {
    match kind {
        Kind::U8 => (*(p as *const u8) as f32 - 128.0) / 128.0,
        Kind::S16 => (p as *const i16).read_unaligned() as f32 / 32768.0,
        Kind::S24 => { let b = (p as *const [u8; 3]).read(); i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2147483648.0 }
        Kind::S32 => (p as *const i32).read_unaligned() as f32 / 2147483648.0,
        Kind::F32 => (p as *const f32).read_unaligned(),
    }
}
/// A smooth line through four samples, at `t` between the middle two.
fn between(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 { let (p, q, r) = (0.5 * (c - a), a - 2.5 * b + 2.0 * c - 0.5 * d, 0.5 * (d - a) + 1.5 * (b - c)); ((r * t + q) * t + p) * t + b }

impl Sound {
    /// Its part of the next piece of the mix, which begins at the card's frame `now`.
    fn add(&self, room: &mut [f32], n: usize, rate: u32, ear: &Ear, now: u64) {
        let f = *self.format.lock().unwrap();
        let mut g = self.st.lock().unwrap();
        if !g.plays { return }
        let (frame, from) = (f.frame(), f.channels as usize);
        let frames = self.memory.len / frame;
        if frames == 0 { g.plays = false; return }
        let (mut sides, mut behind, mut pitch) = ([1.0; 2], 0.0, 1.0);
        if self.flags & 0x10 != 0 { (sides, behind, pitch) = in_space(&g.three, ear, self.flags & 0x2_0000 != 0); }
        let v = amount(g.volume);
        sides = [sides[0] * v * amount(-g.pan.max(0)), sides[1] * v * amount(g.pan.min(0))];
        let step = g.rate as f64 / rate as f64 * pitch as f64;
        g.speed = step;
        let again = g.again;
        let at = |i: i64, c: usize| -> f32 {
            let i = if again { i.rem_euclid(frames as i64) } else if i < 0 || i >= frames as i64 { return 0.0 } else { i };
            unsafe { sample(f.kind, self.memory.at + i as usize * frame + c * f.kind.bytes()) }
        };
        let (begin, every) = (g.at, room.len() / n);
        for (k, out) in room.chunks_exact_mut(n).enumerate() {
            let p = begin + k as f64 * step;
            if !again && p >= frames as f64 { break }
            let (i, t) = (p.floor() as i64, p.fract() as f32);
            let one = |c: usize| if t == 0.0 { at(i, c) } else { between(at(i - 1, c), at(i, c), at(i + 1, c), at(i + 2, c), t) };
            let (l, r) = match from {
                1 => { let x = one(0); (x, x) }
                2 => (one(0), one(1)),
                _ if n >= from => { for (c, o) in out.iter_mut().enumerate().take(from) { *o += one(c) * sides[c & 1]; } continue }
                // (more speakers than there are: the middle on both, the low one left out, the ones behind softer on their side)
                _ => { let (mut l, mut r) = (one(0), one(1)); for c in 2..from { let x = one(c) * std::f32::consts::FRAC_1_SQRT_2; match c { 2 => { l += x; r += x; } 3 => {} c if c & 1 == 0 => l += x, _ => r += x } } (l, r) }
            };
            let (l, r) = (l * sides[0], r * sides[1]);
            match n { 1 => out[0] += (l + r) / 2.0, _ => { out[0] += l; out[1] += r; if behind > 0.0 && n >= 6 { let far = behind; out[0] -= l * far; out[1] -= r * far; out[4] += l * far; out[5] += r * far; } } }
        }
        let went = every as f64 * step;
        let whole = frames as f64;
        // The places the program wants to hear of, each at the moment it will be heard.
        let mut due = self.card.due.lock().unwrap();
        for &Mark(mark, h) in g.marks.iter().filter(|m| m.0 != u32::MAX) {
            let m = (mark as usize / frame) as f64;
            let mut d = m - begin;
            if d < 0.0 { if !again { continue } d += whole; }
            while d < went { if again || begin + d < whole { due.push((now + (d / step) as u64, h)); } d += whole; if !again { break } }
        }
        g.since += went;
        if !again && begin + went >= whole {
            let end = now + ((whole - begin) / step).max(0.0) as u64;
            (g.plays, g.at, g.ends) = (false, 0.0, Some(end));
            for &Mark(_, h) in g.marks.iter().filter(|m| m.0 == u32::MAX) { due.push((end, h)); }
        } else { g.at = (begin + went) % whole; }
    }
    /// Where it's heard, and up to where it's mixed already (in bytes), and whether it still sounds.
    fn cursors(&self) -> (u32, u32, bool) {
        let f = *self.format.lock().unwrap();
        let (frame, whole) = (f.frame(), (self.memory.len / f.frame()).max(1) as f64);
        let (mixed, heard) = match self.card.out.get() { Some(Some(s)) => { let m = *self.card.mixed.lock().unwrap(); (m, s.heard()) } _ => (0, 0) };
        let g = self.st.lock().unwrap();
        let wait = mixed.saturating_sub(heard) as f64 * g.speed;
        if let Some(e) = g.ends { if heard < e { let at = (whole - (e - heard) as f64 * g.speed).clamp(0.0, whole - 1.0); return (at as u32 * frame as u32, 0, true) } }
        let at = (g.at - wait.min(g.since)).rem_euclid(whole);
        if !g.plays { let x = g.at as u32 * frame as u32; return (x, x, false) }
        (at as u32 * frame as u32, g.at as u32 * frame as u32, true)
    }
}
// When neither the program's DirectSound nor any sound of it is there any more, only the mixing has the card: then it ends.
impl Drop for Sounds { fn drop(&mut self) { if let Some(c) = self.card.get() { c.left(); } } }
impl Drop for Sound { fn drop(&mut self) { self.card.left(); } }

// ---- what the program sees
struct Sounds { card: OnceLock<Arc<Card>>, level: AtomicU32 }
macro_rules! card { ($me:expr) => { match $me.card.get() { Some(c) => c, None => return NOT_BEGUN } } }

unsafe fn faces(s: Sound) -> usize {
    let (first, marks, three) = (s.first, s.flags & 0x100 != 0, s.flags & 0x10 != 0);
    let card = s.card.clone();
    let s = Arc::new(s);
    card.all.lock().unwrap().push(Arc::downgrade(&s));
    let b = Buffer(s);
    if first { make(b, [&BUFFER, &LISTENER]).given(0) } else { match (marks, three) { (false, false) => make(b, [&BUFFER]).given(0), (true, false) => make(b, [&BUFFER, &MARKS]).given(0), (false, true) => make(b, [&BUFFER, &SPACE]).given(0), _ => make(b, [&BUFFER, &MARKS, &SPACE]).given(0) } }
}
fn state(rate: u32) -> State { State { plays: false, again: false, at: 0.0, since: 0.0, speed: 1.0, rate, volume: 0, pan: 0, three: THREE, marks: Vec::new(), ends: None } }

face! { SOUNDS for Sounds: [SOUND[0], SOUND[1]] {
    fn CreateSoundBuffer(me, d: *const u32, out: *mut usize, outer: usize) -> Hr {
        if d.is_null() || out.is_null() { return ARGUMENT }
        *out = 0;
        let c = card!(me);
        let (size, flags, len, p) = (*d as usize, *d.add(1), *d.add(2) as usize, word(d.add(4) as usize) as *const u8);
        // (with or without the id for how it sounds in space)
        if size != 16 + long() && size != 32 + long() { return ARGUMENT }
        if flags & 1 != 0 {
            if len != 0 || !p.is_null() { return ARGUMENT }
            let f = Format { kind: Kind::S16, rate: 48000, channels: 2, mask: 0 };
            *out = faces(Sound { card: c.clone(), memory: Arc::new(Memory { at: k32::HeapAlloc(k32::HEAP, 8, 16), len: 0 }), format: Mutex::new(f), flags, first: true, st: Mutex::new(state(f.rate)) });
            return OK;
        }
        let Some(f) = format(p) else { return BAD_FORMAT };
        if !(4..=0x0fff_ffff).contains(&len) { return ARGUMENT }
        if flags & 0x10 != 0 && f.channels != 1 { return ARGUMENT }
        let at = k32::HeapAlloc(k32::HEAP, 8, len + 16);
        if at == 0 { return MEMORY }
        if f.kind == Kind::U8 { std::ptr::write_bytes(at as *mut u8, 128, len); }
        *out = faces(Sound { card: c.clone(), memory: Arc::new(Memory { at, len }), format: Mutex::new(f), flags, first: false, st: Mutex::new(state(f.rate)) });
        OK
    }
    fn GetCaps(me, p: *mut [u32; 24]) -> Hr {
        if p.is_null() || (*p)[0] != 96 { return ARGUMENT }
        card!(me);
        *p = [0; 24];
        ((*p)[0], (*p)[1], (*p)[2], (*p)[3], (*p)[4]) = (96, 0xf5f, 100, 200_000, 1);
        OK
    }
    fn DuplicateSoundBuffer(me, of: usize, out: *mut usize) -> Hr {
        if out.is_null() { return ARGUMENT }
        *out = 0;
        let c = card!(me);
        if !is_ours(of, &BUFFER) { return ARGUMENT }
        let s = &object::<Buffer>(of as *const Face).0;
        if s.first { return NOT_THIS }
        let f = *s.format.lock().unwrap();
        let mut st = state(f.rate);
        { let g = s.st.lock().unwrap(); (st.rate, st.volume, st.pan, st.three) = (g.rate, g.volume, g.pan, g.three); }
        *out = faces(Sound { card: c.clone(), memory: s.memory.clone(), format: Mutex::new(f), flags: s.flags, first: false, st: Mutex::new(st) });
        OK
    }
    fn SetCooperativeLevel(me, window: usize, level: u32) -> Hr { card!(me); if !(1..=4).contains(&level) { return ARGUMENT } me.level.store(level, SeqCst); OK }
    fn Compact(me) -> Hr { card!(me); if me.level.load(SeqCst) < 2 { return LEVEL } OK }
    fn GetSpeakerConfig(me, out: *mut u32) -> Hr { let c = card!(me); let s = c.speakers.load(SeqCst); *out = if s != 0 { s } else { match c.about().map_or(2, |d| d.channels) { 1 => 2, 4 => 3, 6 | 7 => 9, 8 => 8, _ => 0x14_0004 } }; OK }
    fn SetSpeakerConfig(me, v: u32) -> Hr { card!(me).speakers.store(v, SeqCst); OK }
    fn Initialize(me, g: *const Guid) -> Hr { if me.card.get().is_some() { return ALREADY } match device(g, false) { Ok(d) => { let _ = me.card.set(Card::new(d)); OK } Err(e) => e } }
    fn VerifyCertification(me, out: *mut u32) -> Hr { *out = 0; OK }
} }

struct Buffer(Arc<Sound>);
impl Drop for Buffer { fn drop(&mut self) { self.0.st.lock().unwrap().plays = false; } }
fn clean(v: f32) -> bool { v.is_finite() }

face! { BUFFER for Buffer: [facts::IID_IDirectSoundBuffer, facts::IID_IDirectSoundBuffer8] {
    fn GetCaps(me, p: *mut [u32; 5]) -> Hr { if p.is_null() || (*p)[0] < 20 { return ARGUMENT } let s = &me.0; *p = [(*p)[0], if s.first { s.flags } else { s.flags & !4 | 8 }, if s.first { 32768 } else { s.memory.len as u32 }, 0, 0]; OK }
    fn GetCurrentPosition(me, play: *mut u32, write: *mut u32) -> Hr { let (a, b, _) = me.0.cursors(); if !play.is_null() { *play = a; } if !write.is_null() { *write = b; } OK }
    fn GetFormat(me, to: *mut u8, room: u32, n: *mut u32) -> Hr {
        let b = written(&me.0.format.lock().unwrap());
        // (the plain kind is written the plain way, as programs expect it back)
        let f = *me.0.format.lock().unwrap();
        let mut b = b.to_vec();
        if f.channels <= 2 { b.truncate(18); b[0] = if f.kind == Kind::F32 { 3 } else { 1 }; b[1] = 0; b[16] = 0; }
        if to.is_null() { if n.is_null() { return ARGUMENT } *n = b.len() as u32; return OK }
        let k = b.len().min(room as usize);
        std::ptr::copy_nonoverlapping(b.as_ptr(), to, k);
        if !n.is_null() { *n = k as u32; }
        OK
    }
    fn GetVolume(me, v: *mut i32) -> Hr { if me.0.flags & 0x80 == 0 { return NO_CONTROL } *v = if me.0.first { me.0.card.volume.load(SeqCst) as i32 } else { me.0.st.lock().unwrap().volume }; OK }
    fn GetPan(me, v: *mut i32) -> Hr { if me.0.flags & 0x40 == 0 { return NO_CONTROL } *v = if me.0.first { me.0.card.pan.load(SeqCst) as i32 } else { me.0.st.lock().unwrap().pan }; OK }
    fn GetFrequency(me, v: *mut u32) -> Hr { if me.0.flags & 0x20 == 0 && !me.0.first { return NO_CONTROL } *v = me.0.st.lock().unwrap().rate; OK }
    fn GetStatus(me, v: *mut u32) -> Hr { if v.is_null() { return ARGUMENT } let (_, _, on) = me.0.cursors(); let g = me.0.st.lock().unwrap(); *v = if on || me.0.first && g.plays { 1 | if g.again { 4 } else { 0 } } else { 0 }; OK }
    fn Initialize(me, of: usize, d: usize) -> Hr { ALREADY }
    fn Lock(me, at: u32, n: u32, p1: *mut usize, n1: *mut u32, p2: *mut usize, n2: *mut u32, flags: u32) -> Hr {
        let s = &me.0;
        if p1.is_null() || n1.is_null() { return ARGUMENT }
        (*p1, *n1) = (0, 0);
        if !p2.is_null() { *p2 = 0; }
        if !n2.is_null() { *n2 = 0; }
        // (writing into the mix itself was for cards of long ago)
        if s.first { return LEVEL }
        let len = s.memory.len;
        let at = if flags & 1 != 0 { s.cursors().1 } else { at } as usize;
        let n = if flags & 2 != 0 { len } else { n as usize };
        if at >= len || n > len || n == 0 { return ARGUMENT }
        let first = n.min(len - at);
        (*p1, *n1) = (s.memory.at + at, first as u32);
        if first < n && !p2.is_null() && !n2.is_null() { (*p2, *n2) = (s.memory.at, (n - first) as u32); }
        OK
    }
    fn Play(me, x: u32, priority: u32, flags: u32) -> Hr {
        let s = &me.0;
        if s.first { let mut g = s.st.lock().unwrap(); (g.plays, g.again) = (false, true); return OK }
        { let mut g = s.st.lock().unwrap(); g.again = flags & 1 != 0; if !g.plays { (g.plays, g.since, g.ends) = (true, 0.0, None); } }
        if s.card.go() { OK } else { s.st.lock().unwrap().plays = false; NO_DRIVER }
    }
    fn SetCurrentPosition(me, at: u32) -> Hr { let s = &me.0; if s.first { return NOT_THIS } if at as usize >= s.memory.len { return ARGUMENT } let k = s.format.lock().unwrap().frame() as u32; let mut g = s.st.lock().unwrap(); (g.at, g.since, g.ends) = ((at / k) as f64, 0.0, None); OK }
    fn SetFormat(me, p: *const u8) -> Hr { if !me.0.first { return NOT_THIS } let Some(f) = format(p) else { return BAD_FORMAT }; *me.0.format.lock().unwrap() = f; me.0.st.lock().unwrap().rate = f.rate; OK }
    fn SetVolume(me, v: i32) -> Hr { if me.0.flags & 0x80 == 0 { return NO_CONTROL } if !(-10000..=0).contains(&v) { return ARGUMENT } if me.0.first { me.0.card.volume.store(v as u32, SeqCst); } else { me.0.st.lock().unwrap().volume = v; } OK }
    fn SetPan(me, v: i32) -> Hr { if me.0.flags & 0x40 == 0 { return NO_CONTROL } if !(-10000..=10000).contains(&v) { return ARGUMENT } if me.0.first { me.0.card.pan.store(v as u32, SeqCst); } else { me.0.st.lock().unwrap().pan = v; } OK }
    fn SetFrequency(me, v: u32) -> Hr { if me.0.flags & 0x20 == 0 { return NO_CONTROL } let own = me.0.format.lock().unwrap().rate; if v != 0 && !(100..=200_000).contains(&v) { return ARGUMENT } me.0.st.lock().unwrap().rate = if v == 0 { own } else { v }; OK }
    fn Stop(me) -> Hr {
        let mut g = me.0.st.lock().unwrap();
        if g.plays { g.plays = false; for &Mark(_, h) in g.marks.iter().filter(|m| m.0 == u32::MAX) { tell(h); } }
        g.ends = None;
        OK
    }
    fn Unlock(me, p1: usize, n1: u32, p2: usize, n2: u32) -> Hr { OK }
    fn Restore(me) -> Hr { OK }
    fn SetFX(me, n: u32, d: usize, r: *mut u32) -> Hr { if me.0.flags & 0x200 == 0 { return NO_CONTROL } if n == 0 { return OK } if !r.is_null() { for i in 0..n as usize { *r.add(i) = 5; } } bad(0x8878_00dc) }
    fn AcquireResources(me, flags: u32, n: u32, r: *mut u32) -> Hr { OK }
    fn GetObjectInPath(me, g: *const Guid, i: u32, iid: *const Guid, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = 0; bad(0x8878_1161) }
} }

face! { MARKS for Buffer: [facts::IID_IDirectSoundNotify] {
    fn SetNotificationPositions(me, n: u32, p: *const u8) -> Hr {
        if n > 0 && p.is_null() { return ARGUMENT }
        let all = marks(n, p);
        if all.iter().any(|m| m.0 != u32::MAX && m.0 as usize >= me.0.memory.len) { return ARGUMENT }
        let mut g = me.0.st.lock().unwrap();
        if g.plays { return NOT_THIS }
        g.marks = all;
        OK
    }
} }

// Changes that should wait for CommitDeferredSettings are done at once: what a game sets for one picture then comes a few thousandths of a second apart.
face! { SPACE for Buffer: [facts::IID_IDirectSound3DBuffer] {
    fn GetAllParameters(me, p: *mut Three) -> Hr { if p.is_null() { return ARGUMENT } *p = me.0.st.lock().unwrap().three; OK }
    fn GetConeAngles(me, a: *mut u32, b: *mut u32) -> Hr { let t = me.0.st.lock().unwrap().three; (*a, *b) = (t.inside, t.outside); OK }
    fn GetConeOrientation(me, v: *mut V3) -> Hr { *v = me.0.st.lock().unwrap().three.front; OK }
    fn GetConeOutsideVolume(me, v: *mut i32) -> Hr { *v = me.0.st.lock().unwrap().three.outside_volume; OK }
    fn GetMaxDistance(me, v: *mut f32) -> Hr { *v = me.0.st.lock().unwrap().three.most; OK }
    fn GetMinDistance(me, v: *mut f32) -> Hr { *v = me.0.st.lock().unwrap().three.least; OK }
    fn GetMode(me, v: *mut u32) -> Hr { *v = me.0.st.lock().unwrap().three.mode; OK }
    fn GetPosition(me, v: *mut V3) -> Hr { *v = me.0.st.lock().unwrap().three.place; OK }
    fn GetVelocity(me, v: *mut V3) -> Hr { *v = me.0.st.lock().unwrap().three.speed; OK }
    fn SetAllParameters(me, p: *const Three, how: u32) -> Hr { if p.is_null() || (*p).size != 64 || (*p).mode > 2 { return ARGUMENT } me.0.st.lock().unwrap().three = *p; OK }
    fn SetConeAngles(me, a: u32, b: u32, how: u32) -> Hr { if a > 360 || b > 360 || a > b { return ARGUMENT } let mut g = me.0.st.lock().unwrap(); (g.three.inside, g.three.outside) = (a, b); OK }
    fn SetConeOrientation(me, x: f32, y: f32, z: f32, how: u32) -> Hr { me.0.st.lock().unwrap().three.front = [x, y, z]; OK }
    fn SetConeOutsideVolume(me, v: i32, how: u32) -> Hr { if !(-10000..=0).contains(&v) { return ARGUMENT } me.0.st.lock().unwrap().three.outside_volume = v; OK }
    fn SetMaxDistance(me, v: f32, how: u32) -> Hr { if !clean(v) || v < 0.0 { return ARGUMENT } me.0.st.lock().unwrap().three.most = v; OK }
    fn SetMinDistance(me, v: f32, how: u32) -> Hr { if !clean(v) || v < 0.0 { return ARGUMENT } me.0.st.lock().unwrap().three.least = v; OK }
    fn SetMode(me, v: u32, how: u32) -> Hr { if v > 2 { return ARGUMENT } me.0.st.lock().unwrap().three.mode = v; OK }
    fn SetPosition(me, x: f32, y: f32, z: f32, how: u32) -> Hr { me.0.st.lock().unwrap().three.place = [x, y, z]; OK }
    fn SetVelocity(me, x: f32, y: f32, z: f32, how: u32) -> Hr { me.0.st.lock().unwrap().three.speed = [x, y, z]; OK }
} }
face! { LISTENER for Buffer: [facts::IID_IDirectSound3DListener] {
    fn GetAllParameters(me, p: *mut Ear) -> Hr { if p.is_null() { return ARGUMENT } *p = *me.0.card.ear.lock().unwrap(); OK }
    fn GetDistanceFactor(me, v: *mut f32) -> Hr { *v = me.0.card.ear.lock().unwrap().distance; OK }
    fn GetDopplerFactor(me, v: *mut f32) -> Hr { *v = me.0.card.ear.lock().unwrap().doppler; OK }
    fn GetOrientation(me, a: *mut V3, b: *mut V3) -> Hr { let e = *me.0.card.ear.lock().unwrap(); (*a, *b) = (e.front, e.top); OK }
    fn GetPosition(me, v: *mut V3) -> Hr { *v = me.0.card.ear.lock().unwrap().place; OK }
    fn GetRolloffFactor(me, v: *mut f32) -> Hr { *v = me.0.card.ear.lock().unwrap().rolloff; OK }
    fn GetVelocity(me, v: *mut V3) -> Hr { *v = me.0.card.ear.lock().unwrap().speed; OK }
    fn SetAllParameters(me, p: *const Ear, how: u32) -> Hr { if p.is_null() || (*p).size != 64 { return ARGUMENT } *me.0.card.ear.lock().unwrap() = *p; OK }
    fn SetDistanceFactor(me, v: f32, how: u32) -> Hr { if !clean(v) || v <= 0.0 { return ARGUMENT } me.0.card.ear.lock().unwrap().distance = v; OK }
    fn SetDopplerFactor(me, v: f32, how: u32) -> Hr { if !(0.0..=10.0).contains(&v) { return ARGUMENT } me.0.card.ear.lock().unwrap().doppler = v; OK }
    fn SetOrientation(me, a: f32, b: f32, c: f32, x: f32, y: f32, z: f32, how: u32) -> Hr { let mut e = me.0.card.ear.lock().unwrap(); (e.front, e.top) = ([a, b, c], [x, y, z]); OK }
    fn SetPosition(me, x: f32, y: f32, z: f32, how: u32) -> Hr { me.0.card.ear.lock().unwrap().place = [x, y, z]; OK }
    fn SetRolloffFactor(me, v: f32, how: u32) -> Hr { if !(0.0..=10.0).contains(&v) { return ARGUMENT } me.0.card.ear.lock().unwrap().rolloff = v; OK }
    fn SetVelocity(me, x: f32, y: f32, z: f32, how: u32) -> Hr { me.0.card.ear.lock().unwrap().speed = [x, y, z]; OK }
    fn CommitDeferredSettings(me) -> Hr { OK }
} }

// ---- recording
struct Recorder { device: OnceLock<Option<String>> }
face! { RECORDER for Recorder: [RECORD] {
    fn CreateCaptureBuffer(me, d: *const u32, out: *mut usize, outer: usize) -> Hr {
        if d.is_null() || out.is_null() { return ARGUMENT }
        *out = 0;
        let Some(name) = me.device.get() else { return NOT_BEGUN };
        let (len, p) = (*d.add(2) as usize, word(d.add(4) as usize) as *const u8);
        let Some(f) = format(p) else { return BAD_FORMAT };
        if len < f.frame() || len > 0x0fff_ffff { return ARGUMENT }
        let Some(stream) = Stream::new(f, f.rate as usize, f.rate.div_ceil(100), true, false, name.clone()) else { return NO_DRIVER };
        let at = k32::HeapAlloc(k32::HEAP, 8, len + 16);
        if at == 0 { return MEMORY }
        let t = Arc::new(Tape { stream, memory: Memory { at, len }, flags: *d.add(1), st: Mutex::new(Turn { on: false, again: false, at: 0, marks: Vec::new() }), more: Condvar::new(), over: AtomicBool::new(false) });
        let w = t.clone();
        let _ = std::thread::Builder::new().name("DirectSound".into()).spawn(move || w.run());
        *out = make(Take(t), [&TAKE, &TAKE_MARKS]).given(0);
        OK
    }
    fn GetCaps(me, p: *mut [u32; 4]) -> Hr { if p.is_null() || (*p)[0] != 16 { return ARGUMENT } *p = [16, 0, 0xf_ffff, 2]; OK }
    fn Initialize(me, g: *const Guid) -> Hr { if me.device.get().is_some() { return ALREADY } match device(g, true) { Ok(d) => { let _ = me.device.set(d); OK } Err(e) => e } }
} }
struct Turn { on: bool, again: bool, at: usize, marks: Vec<Mark> }
struct Tape { stream: Stream, memory: Memory, flags: u32, st: Mutex<Turn>, more: Condvar, over: AtomicBool }
impl Tape {
    fn run(&self) {
        loop {
            { let mut g = self.st.lock().unwrap(); while !g.on { if self.over.load(SeqCst) { return } g = self.more.wait(g).unwrap(); } }
            if self.over.load(SeqCst) { return }
            if !self.stream.wait(1, Duration::from_millis(20)) { continue }
            let mut g = self.st.lock().unwrap();
            if !g.on { continue }
            let (len, frame) = (self.memory.len / self.stream.format.frame() * self.stream.format.frame(), self.stream.format.frame());
            let (b, _, _) = self.stream.read(if g.again { len } else { len - g.at } / frame);
            let (a, n) = (g.at, b.len());
            for (i, c) in b.chunks(frame).enumerate() { unsafe { std::ptr::copy_nonoverlapping(c.as_ptr(), (self.memory.at + (a + i * frame) % len) as *mut u8, frame); } }
            for &Mark(m, h) in g.marks.iter().filter(|m| m.0 != u32::MAX) { if (m as usize + len - a) % len < n { tell(h); } }
            g.at = a + n;
            if !g.again && g.at >= len { g.on = false; self.stream.stop(); for &Mark(_, h) in g.marks.iter().filter(|m| m.0 == u32::MAX) { tell(h); } }
            g.at %= len;
        }
    }
}
struct Take(Arc<Tape>);
impl Drop for Take { fn drop(&mut self) { self.0.over.store(true, SeqCst); self.0.st.lock().unwrap().on = false; self.0.stream.stop(); self.0.more.notify_all(); } }
face! { TAKE for Take: [facts::IID_IDirectSoundCaptureBuffer, facts::IID_IDirectSoundCaptureBuffer8] {
    fn GetCaps(me, p: *mut [u32; 4]) -> Hr { if p.is_null() || (*p)[0] != 16 { return ARGUMENT } *p = [16, me.0.flags, me.0.memory.len as u32, 0]; OK }
    fn GetCurrentPosition(me, take: *mut u32, read: *mut u32) -> Hr { let at = me.0.st.lock().unwrap().at as u32; if !take.is_null() { *take = at; } if !read.is_null() { *read = at; } OK }
    fn GetFormat(me, to: *mut u8, room: u32, n: *mut u32) -> Hr { let b = written(&me.0.stream.format); if to.is_null() { *n = 40; return OK } let k = 40.min(room as usize); std::ptr::copy_nonoverlapping(b.as_ptr(), to, k); if !n.is_null() { *n = k as u32; } OK }
    fn GetStatus(me, v: *mut u32) -> Hr { let g = me.0.st.lock().unwrap(); *v = if g.on { 1 | if g.again { 2 } else { 0 } } else { 0 }; OK }
    fn Initialize(me, of: usize, d: usize) -> Hr { ALREADY }
    fn Lock(me, at: u32, n: u32, p1: *mut usize, n1: *mut u32, p2: *mut usize, n2: *mut u32, flags: u32) -> Hr {
        if p1.is_null() || n1.is_null() { return ARGUMENT }
        let (at, len) = (at as usize, me.0.memory.len);
        let n = if flags & 1 != 0 { len } else { n as usize };
        if at >= len || n > len || n == 0 { return ARGUMENT }
        let first = n.min(len - at);
        (*p1, *n1) = (me.0.memory.at + at, first as u32);
        if !p2.is_null() { *p2 = if first < n { me.0.memory.at } else { 0 }; }
        if !n2.is_null() { *n2 = (n - first) as u32; }
        OK
    }
    fn Start(me, flags: u32) -> Hr { let t = &me.0; { let mut g = t.st.lock().unwrap(); (g.on, g.again) = (true, flags & 1 != 0); } t.stream.start(); t.more.notify_all(); OK }
    fn Stop(me) -> Hr { let t = &me.0; let mut g = t.st.lock().unwrap(); if g.on { g.on = false; t.stream.stop(); for &Mark(_, h) in g.marks.iter().filter(|m| m.0 == u32::MAX) { tell(h); } } OK }
    fn Unlock(me, p1: usize, n1: u32, p2: usize, n2: u32) -> Hr { OK }
    fn GetObjectInPath(me, g: *const Guid, i: u32, iid: *const Guid, out: *mut usize) -> Hr { if out.is_null() { return POINTER } *out = 0; bad(0x8878_1161) }
    fn GetFXStatus(me, n: u32, v: *mut u32) -> Hr { NOT_THIS }
} }
face! { TAKE_MARKS for Take: [facts::IID_IDirectSoundNotify] {
    fn SetNotificationPositions(me, n: u32, p: *const u8) -> Hr { if n > 0 && p.is_null() { return ARGUMENT } me.0.st.lock().unwrap().marks = marks(n, p); OK }
} }

/// Tells a program which devices there are, the usual one first and without an id. It stops when the program has seen enough.
unsafe fn list(record: bool, wide: bool, f: Back, with: usize) -> Hr {
    if f == 0 { return ARGUMENT }
    let f: extern "win64" fn(*const Guid, usize, usize, usize) -> i32 = std::mem::transmute(f);
    let all: Vec<Device> = pulse::server().map(|s| s.devices().all).unwrap_or_default().into_iter().filter(|d| d.record == record).collect();
    if all.is_empty() { return OK }
    let say = |g: *const Guid, name: &str, module: &str| {
        let text = |t: &str| if wide { Low::text(t) } else { Low::bytes(&[t.as_bytes(), &[0]].concat()) };
        let (a, b) = (text(name), text(module));
        f(g, a.at(), b.at(), with) != 0
    };
    if !say(std::ptr::null(), if record { "Primary Sound Capture Driver" } else { "Primary Sound Driver" }, "") { return OK }
    for d in &all { let g = id_of(&d.name); if !say(&g, &d.says, &format!("{g}")) { break } }
    OK
}
unsafe fn begin_record(g: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() { return ARGUMENT }
    *out = 0;
    let d = match device(g, true) { Ok(d) => d, Err(e) => return e };
    let c = OnceLock::new();
    let _ = c.set(d);
    hand(Recorder { device: c }, [&RECORDER], &RECORD, out)
}

#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static Table)> { [&SOUNDS, &BUFFER, &MARKS, &SPACE, &LISTENER, &RECORDER, &TAKE, &TAKE_MARKS].into_iter().map(|t| (&[][..], t)).collect() }

win! {
    fn DirectSoundCreate(g: *const Guid, out: *mut usize, outer: usize) -> Hr { begin(g, &SOUND[0], out) }
    fn DirectSoundCreate8(g: *const Guid, out: *mut usize, outer: usize) -> Hr { begin(g, &SOUND[1], out) }
    fn DirectSoundEnumerateA(f: Back, with: usize) -> Hr { list(false, false, f, with) }
    fn DirectSoundEnumerateW(f: Back, with: usize) -> Hr { list(false, true, f, with) }
    fn DirectSoundCaptureCreate(g: *const Guid, out: *mut usize, outer: usize) -> Hr { begin_record(g, out) }
    fn DirectSoundCaptureCreate8(g: *const Guid, out: *mut usize, outer: usize) -> Hr { begin_record(g, out) }
    fn DirectSoundCaptureEnumerateA(f: Back, with: usize) -> Hr { list(true, false, f, with) }
    fn DirectSoundCaptureEnumerateW(f: Back, with: usize) -> Hr { list(true, true, f, with) }
    fn GetDeviceID(g: *const Guid, out: *mut Guid) -> Hr {
        if g.is_null() || out.is_null() { return ARGUMENT }
        *out = *g;
        if (*g).0 & !3 == 0xdef0_0000 && (*g).1 == 0x9c6d { let Some(d) = pulse::server().and_then(|s| s.devices().usual((*g).0 & 1 != 0).cloned()) else { return NO_DRIVER }; *out = id_of(&d.name); }
        OK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_in_space_is_where_it_is() {
        let t = |place: V3| Three { place, ..THREE };
        let (s, b, p) = in_space(&t([5.0, 0.0, 0.0]), &EAR, false);
        assert!(s[1] > 0.19 && s[1] < 0.21 && s[0] < 0.01 && b == 0.0 && p == 1.0, "{s:?}");
        let (s, b, _) = in_space(&t([0.0, 0.0, -2.0]), &EAR, false);
        assert!((s[0] - s[1]).abs() < 1e-4 && (s[0] - 0.5).abs() < 1e-3 && b == 1.0);
        // turned around, right is left
        let (s, _, _) = in_space(&t([5.0, 0.0, 0.0]), &Ear { front: [0.0, 0.0, -1.0], ..EAR }, false);
        assert!(s[0] > 0.19 && s[1] < 0.01);
        // coming nearer at a tenth of the speed of sound: higher
        let (_, _, p) = in_space(&Three { speed: [0.0, 0.0, -34.33], ..t([0.0, 0.0, 10.0]) }, &EAR, false);
        assert!((p - 1.0 / 0.9).abs() < 1e-3, "{p}");
        assert_eq!(in_space(&Three { most: 3.0, ..t([0.0, 0.0, 10.0]) }, &EAR, true).0, [0.0, 0.0]);
        assert!((amount(-600) - 0.501).abs() < 1e-3 && amount(-10000) == 0.0);
        assert!((between(0.0, 1.0, 2.0, 3.0, 0.25) - 1.25).abs() < 1e-6);
    }
}
