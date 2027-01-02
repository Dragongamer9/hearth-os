//! DirectInput 8: controllers the older way, each with the buttons and axes it had on Windows, and keyboard and mouse. Keyboard and mouse come from
//! the program's own windows (user32): nobody may listen to them past the window that has them.

use std::{collections::VecDeque, sync::{atomic::{AtomicU64, Ordering::*}, Arc, Mutex}, time::Duration};

use super::{all, Axis, Pad, State};
use crate::{com::{self, *}, facts, k32, run, sound::{id_of, pulse::tell}, win::*};

const LOST: Hr = facts::DIERR_INPUTLOST;
const NOT_TAKEN: Hr = facts::DIERR_NOTACQUIRED;
const TAKEN: Hr = facts::DIERR_ACQUIRED;
const NOT_READY: Hr = facts::DIERR_NOTINITIALIZED;
const NO_SUCH: Hr = facts::DIERR_OBJECTNOTFOUND;
const NOT_KEPT: Hr = facts::DIERR_NOTBUFFERED;
const OLDER: Hr = facts::DIERR_OLDDIRECTINPUTVERSION;

use facts::{CLSID_DirectInput8 as CLASS, GUID_Button as BUTTON, GUID_Key as KEY, GUID_RxAxis as RX, GUID_RyAxis as RY, GUID_RzAxis as RZ, GUID_Slider as SLIDER, GUID_SysKeyboard as KEYBOARD, GUID_SysMouse as MOUSE, GUID_XAxis as X, GUID_YAxis as Y, GUID_ZAxis as Z, GUID_POV as POV};

/// What a property is asked by: small numbers in place of an id's address, as Microsoft's own dinput.h numbers them (README: "Where the facts come from").
mod prop { pub const ROOM: usize = 1; pub const RELATIVE: usize = 2; pub const STEP: usize = 3; pub const RANGE: usize = 4; pub const DEAD: usize = 5; pub const FULL: usize = 6; pub const SPRING: usize = 9; pub const MEASURED: usize = 10; pub const NAME: usize = 13; pub const PRODUCT: usize = 14; pub const NUMBER: usize = 15; pub const PHYSICAL: usize = 18; pub const LOGICAL: usize = 19; pub const KEY_NAME: usize = 20; pub const WORD: usize = 22; pub const MAKE: usize = 24; }

/// Where a thing's state comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum From { Axis(u16), /// both triggers on one axis, as Windows shows an Xbox controller's: the left one up, the right one down
    Both(u16, u16), Button(u16), Hat(u16), Key(u8), Move(u8), Click(u8) }
/// One thing of a device. `kind`: what it is (a bit) and which of those it is, as DirectInput writes that down.
#[derive(Clone, Debug)]
pub(super) struct Thing { pub guid: Guid, pub kind: u32, pub from: From, name: String }

const ABS: u32 = facts::DIDFT_ABSAXIS;
const REL: u32 = facts::DIDFT_RELAXIS;
const PUSH: u32 = facts::DIDFT_PSHBUTTON;
const HAT: u32 = facts::DIDFT_POV;

/// A controller's things, in the order its maker's Windows driver has them.
pub(super) fn things(p: &Pad) -> Vec<Thing> {
    let has = |c: u16| p.axes.iter().any(|a| a.code == c);
    let (mut out, mut n) = (Vec::new(), 0);
    let mut put = |guid, from, name: &str| { out.push(Thing { guid, kind: ABS | n << 8, from, name: name.into() }); n += 1; };
    if p.gamepad && p.vendor == 0x45e && has(2) && has(5) && has(3) {
        for (g, c, t) in [(X, 0, "X Axis"), (Y, 1, "Y Axis")] { put(g, From::Axis(c), t); }
        put(Z, From::Both(2, 5), "Z Axis");
        for (g, c, t) in [(RX, 3, "X Rotation"), (RY, 4, "Y Rotation")] { put(g, From::Axis(c), t); }
    } else if p.gamepad && p.vendor == 0x54c {
        for (g, c, t) in [(X, 0, "X Axis"), (Y, 1, "Y Axis"), (Z, 3, "Z Axis"), (RX, 2, "X Rotation"), (RY, 5, "Y Rotation"), (RZ, 4, "Z Rotation")] { if has(c) { put(g, From::Axis(c), t); } }
    } else {
        for (g, c, t) in [(X, 0, "X Axis"), (Y, 1, "Y Axis"), (Z, 2, "Z Axis"), (RX, 3, "X Rotation"), (RY, 4, "Y Rotation"), (RZ, 5, "Z Rotation"), (SLIDER, 6, "Slider 0"), (SLIDER, 7, "Slider 1"), (SLIDER, 8, "Wheel"), (SLIDER, 9, "Gas"), (SLIDER, 10, "Brake")] { if has(c) { put(g, From::Axis(c), t); } }
    }
    let first: &[u16] = match (p.gamepad, p.vendor) { (true, 0x45e) => &[0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b, 0x13d, 0x13e], (true, 0x54c) => &[0x134, 0x130, 0x131, 0x133, 0x136, 0x137, 0x138, 0x139, 0x13a, 0x13b, 0x13d, 0x13e, 0x13c], _ => &[] };
    let rest = p.keys.iter().filter(|k| !first.contains(k) && !(0x220..0x224).contains(*k) && !(p.gamepad && p.vendor == 0x45e));
    for (i, k) in first.iter().filter(|k| p.keys.contains(k)).chain(rest).take(128).enumerate() { out.push(Thing { guid: BUTTON, kind: PUSH | (i as u32) << 8, from: From::Button(*k), name: format!("Button {i}") }); }
    for (i, c) in [16, 18, 20, 22].into_iter().filter(|c| has(*c)).enumerate() { out.push(Thing { guid: POV, kind: HAT | (i as u32) << 8, from: From::Hat(c), name: "Hat Switch".into() }); }
    out
}

/// DirectInput's number for a key, and the one user32 knows it by.
const KEYS: &[(u8, u8)] = &[
    (0x01, 0x1b), (0x02, b'1'), (0x03, b'2'), (0x04, b'3'), (0x05, b'4'), (0x06, b'5'), (0x07, b'6'), (0x08, b'7'), (0x09, b'8'), (0x0a, b'9'), (0x0b, b'0'), (0x0c, 0xbd), (0x0d, 0xbb), (0x0e, 0x08), (0x0f, 0x09),
    (0x10, b'Q'), (0x11, b'W'), (0x12, b'E'), (0x13, b'R'), (0x14, b'T'), (0x15, b'Y'), (0x16, b'U'), (0x17, b'I'), (0x18, b'O'), (0x19, b'P'), (0x1a, 0xdb), (0x1b, 0xdd), (0x1c, 0x0d), (0x1d, 0xa2),
    (0x1e, b'A'), (0x1f, b'S'), (0x20, b'D'), (0x21, b'F'), (0x22, b'G'), (0x23, b'H'), (0x24, b'J'), (0x25, b'K'), (0x26, b'L'), (0x27, 0xba), (0x28, 0xde), (0x29, 0xc0), (0x2a, 0xa0), (0x2b, 0xdc),
    (0x2c, b'Z'), (0x2d, b'X'), (0x2e, b'C'), (0x2f, b'V'), (0x30, b'B'), (0x31, b'N'), (0x32, b'M'), (0x33, 0xbc), (0x34, 0xbe), (0x35, 0xbf), (0x36, 0xa1), (0x37, 0x6a), (0x38, 0xa4), (0x39, 0x20), (0x3a, 0x14),
    (0x3b, 0x70), (0x3c, 0x71), (0x3d, 0x72), (0x3e, 0x73), (0x3f, 0x74), (0x40, 0x75), (0x41, 0x76), (0x42, 0x77), (0x43, 0x78), (0x44, 0x79), (0x45, 0x90), (0x46, 0x91), (0x47, 0x67), (0x48, 0x68), (0x49, 0x69), (0x4a, 0x6d),
    (0x4b, 0x64), (0x4c, 0x65), (0x4d, 0x66), (0x4e, 0x6b), (0x4f, 0x61), (0x50, 0x62), (0x51, 0x63), (0x52, 0x60), (0x53, 0x6e), (0x56, 0xe2), (0x57, 0x7a), (0x58, 0x7b), (0x9d, 0xa3), (0xb5, 0x6f), (0xb7, 0x2c), (0xb8, 0xa5),
    (0xc5, 0x13), (0xc7, 0x24), (0xc8, 0x26), (0xc9, 0x21), (0xcb, 0x25), (0xcd, 0x27), (0xcf, 0x23), (0xd0, 0x28), (0xd1, 0x22), (0xd2, 0x2d), (0xd3, 0x2e), (0xdb, 0x5b), (0xdc, 0x5c), (0xdd, 0x5d),
];
fn key_down(vk: u8) -> bool { let Some(f) = com::function("user32", "GetAsyncKeyState") else { return false }; let f: extern "win64" fn(i32) -> i16 = unsafe { std::mem::transmute(f) }; f(vk as i32) < 0 }
fn pointer() -> (i32, i32) { let mut p = [0i32; 2]; if let Some(f) = com::function("user32", "GetCursorPos") { let f: extern "win64" fn(*mut i32) -> i32 = unsafe { std::mem::transmute(f) }; f(p.as_mut_ptr()); } (p[0], p[1]) }

#[derive(Clone)]
enum Is { Pad(Arc<Pad>), Keyboard, Mouse }
impl Is {
    fn there(&self) -> bool { match self { Is::Pad(_) => true, Is::Keyboard => com::function("user32", "GetAsyncKeyState").is_some(), Is::Mouse => com::function("user32", "GetCursorPos").is_some() && com::function("user32", "GetAsyncKeyState").is_some() } }
    fn guid(&self) -> Guid { match self { Is::Keyboard => KEYBOARD, Is::Mouse => MOUSE, Is::Pad(p) => id_of(&format!("{:04x}:{:04x} {} {}", p.vendor, p.product, p.name, if p.slot < 99 { p.slot.to_string() } else { p.path.clone() })) } }
    /// (made of its numbers, as Windows does: programs know controllers by it)
    fn product(&self) -> Guid { match self { Is::Pad(p) => Guid((p.product as u32) << 16 | p.vendor as u32, 0, 0, *b"\0\0PIDVID"), i => i.guid() } }
    fn kind(&self) -> u32 { match self { Is::Keyboard => 4 << 8 | facts::DI8DEVTYPE_KEYBOARD, Is::Mouse => 2 << 8 | facts::DI8DEVTYPE_MOUSE, Is::Pad(p) => facts::DIDEVTYPE_HID | 2 << 8 | if p.gamepad { facts::DI8DEVTYPE_GAMEPAD } else { facts::DI8DEVTYPE_JOYSTICK } } }
    fn name(&self) -> String { match self { Is::Keyboard => "Keyboard".into(), Is::Mouse => "Mouse".into(), Is::Pad(p) => if p.vendor == 0x45e && p.gamepad { "Controller (XBOX 360 For Windows)".into() } else { p.name.clone() } } }
    fn things(&self) -> Vec<Thing> {
        match self {
            Is::Pad(p) => things(p),
            Is::Keyboard => KEYS.iter().map(|k| Thing { guid: KEY, kind: PUSH | (k.0 as u32) << 8, from: From::Key(k.1), name: format!("Key {:02X}", k.0) }).collect(),
            Is::Mouse => [(X, 0, "X-axis"), (Y, 1, "Y-axis")].into_iter().map(|(guid, n, t)| Thing { guid, kind: REL | (n as u32) << 8, from: From::Move(n), name: t.into() })
                .chain([1, 2, 4, 5, 6].into_iter().enumerate().map(|(i, k)| Thing { guid: BUTTON, kind: PUSH | (i as u32) << 8, from: From::Click(k), name: format!("Button {i}") })).collect(),
        }
    }
}
fn everything() -> Vec<Is> { [Is::Mouse, Is::Keyboard].into_iter().filter(Is::there).chain(all().into_iter().map(Is::Pad)).collect() }

/// How an axis is shown: between which numbers, and which part around the middle and at the ends counts as being there (in ten thousandths).
#[derive(Clone, Copy)]
pub(super) struct Shown { pub least: i32, pub most: i32, pub dead: u32, pub full: u32 }
fn along(part: f64, s: &Shown) -> i32 {
    let (x, dead, full) = (part * 2.0 - 1.0, s.dead as f64 / 10000.0, s.full as f64 / 10000.0);
    let far = if x.abs() <= dead { 0.0 } else if x.abs() >= full { 1.0 } else { (x.abs() - dead) / (full - dead).max(1e-9) };
    let (a, b) = (s.least as f64, s.most as f64);
    let mid = (a + b) / 2.0;
    (mid + (b - a) / 2.0 * far.copysign(x) + 1e-6).floor() as i32
}
pub(super) fn value(t: &Thing, axes: &[Axis], s: &State, how: &Shown) -> i32 {
    let part = |c: u16| axes.iter().find(|a| a.code == c).filter(|a| a.most > a.least).map_or(0.5, |a| (s.axes[c as usize].clamp(a.least, a.most) as f64 - a.least as f64) / (a.most as f64 - a.least as f64));
    match t.from {
        From::Axis(c) => along(part(c), how),
        From::Both(l, r) => along(0.5 + (part(l) - part(r)) / 2.0, how),
        From::Button(k) => if s.down(k) { 0x80 } else { 0 },
        From::Hat(c) => match (s.axes[c as usize].signum(), s.axes[c as usize + 1].signum()) { (0, -1) => 0, (1, -1) => 4500, (1, 0) => 9000, (1, 1) => 13500, (0, 1) => 18000, (-1, 1) => 22500, (-1, 0) => 27000, (-1, -1) => 31500, _ => -1 },
        _ => 0,
    }
}

/// A thing in the program's own picture of the device: where it is there, and which of ours (none: it asked for one that isn't here, but can do without).
#[derive(Clone, Copy)]
struct Slot { at: u32, kind: u32, which: Option<usize> }
struct Kept { at: u32, value: i32, when: u32, n: u32, word: usize }
struct Live { slots: Vec<Slot>, size: u32, relative: bool, taken: bool, room: usize, kept: VecDeque<Kept>, over: bool, n: u32, shown: Vec<Shown>, words: Vec<usize>, pad: State, read: u64, was: Vec<i32>, spot: (i32, i32), moved: [i32; 2], event: Handle }
struct Device { is: Is, things: Vec<Thing>, l: Mutex<Live>, watch: AtomicU64 }

fn new(is: Is) -> Device {
    let things = is.things();
    let n = things.len();
    Device { is, l: Mutex::new(Live { slots: Vec::new(), size: 0, relative: false, taken: false, room: 0, kept: VecDeque::new(), over: false, n: 0, shown: vec![Shown { least: 0, most: 65535, dead: 0, full: 10000 }; n], words: vec![0; n], pad: State::default(), read: 0, was: vec![0; n], spot: (0, 0), moved: [0; 2], event: 0 }), things, watch: AtomicU64::new(0) }
}

impl Device {
    fn keep(&self, l: &mut Live, i: usize, value: i32, when: u32) {
        let Some(at) = l.slots.iter().find(|s| s.which == Some(i)).map(|s| s.at) else { return };
        l.n = l.n.wrapping_add(1);
        if l.room == 0 { return }
        if l.kept.len() >= l.room { l.over = true; return }
        l.kept.push_back(Kept { at, value, when, n: l.n, word: l.words[i] });
    }
    /// Takes in what happened since. True: something did.
    fn catch_up(&self, l: &mut Live) -> Result<bool, Hr> {
        let mut any = false;
        match &self.is {
            Is::Pad(p) => {
                let Some((now, _)) = p.now() else { l.taken = false; return Err(LOST) };
                let (new, next) = p.since(l.read);
                l.read = next;
                let mut look = |l: &mut Live, when: u32| for (i, t) in self.things.iter().enumerate() { let v = value(t, &p.axes, &l.pad, &l.shown[i]); if v != l.was[i] { l.was[i] = v; any = true; self.keep(l, i, v, when); } };
                for c in new { l.pad.take(c.kind, c.code, c.value); look(l, c.when); }
                // (when more happened than is remembered, at least the end of it is right)
                l.pad = now;
                look(l, unsafe { k32::GetTickCount() });
            }
            _ => {
                let when = unsafe { k32::GetTickCount() };
                if let Is::Mouse = self.is { let p = pointer(); for (n, d) in [p.0 - l.spot.0, p.1 - l.spot.1].into_iter().enumerate() { if d != 0 { l.moved[n] += d; any = true; self.keep(l, n, d, when); } } l.spot = p; }
                for (i, t) in self.things.iter().enumerate() { if let From::Key(k) | From::Click(k) = t.from { let v = if key_down(k) { 0x80 } else { 0 }; if v != l.was[i] { l.was[i] = v; any = true; self.keep(l, i, v, when); } } }
            }
        }
        Ok(any)
    }
    /// Which thing a property is about: by its place in the program's picture, or by its kind and number.
    unsafe fn of(&self, l: &Live, p: *const u32) -> Option<usize> { match *p.add(3) { facts::DIPH_BYOFFSET => l.slots.iter().find(|s| s.at == *p.add(2)).and_then(|s| s.which), facts::DIPH_BYID => self.things.iter().position(|t| t.kind == *p.add(2) & 0xff_ffff), _ => None } }
}

/// Watches a device for a program that wants an event when something happens.
unsafe extern "win64" fn watching(d: usize) -> u32 {
    let d = object::<Device>(d as *const Face);
    let me = d.watch.load(SeqCst);
    while d.watch.load(SeqCst) == me {
        let e = { let mut l = d.l.lock().unwrap(); if !l.taken || l.event == 0 { break } match d.catch_up(&mut l) { Ok(true) | Err(_) => l.event, Ok(false) => 0 } };
        if e != 0 { tell(e); }
        std::thread::sleep(Duration::from_millis(4));
    }
    release(d.at(0) as *const Face);
    0
}

unsafe fn name(to: *mut u8, t: &str, wide: bool) { let v = w(t); let n = v.len().min(259); if wide { put(&v[..n], to as *mut u16, 260); } else { let b: Vec<u8> = t.bytes().take(259).collect(); put(&b, to, 260); } }
/// DIDEVICEINSTANCE
unsafe fn about(i: &Is, p: *mut u8, wide: bool) -> Hr {
    let (size, c) = (*(p as *const u32) as usize, if wide { 520 } else { 260 });
    if size != 40 + 2 * c && size != 60 + 2 * c { return ARGUMENT }
    std::ptr::write_bytes(p.add(4), 0, size - 4);
    *(p.add(4) as *mut Guid) = i.guid();
    *(p.add(20) as *mut Guid) = i.product();
    *(p.add(36) as *mut u32) = i.kind();
    name(p.add(40), &i.name(), wide);
    name(p.add(40 + c), &i.name(), wide);
    if size == 60 + 2 * c { *(p.add(56 + 2 * c) as *mut [u16; 2]) = match i { Is::Keyboard => [1, 6], Is::Mouse => [1, 2], Is::Pad(p) => [1, if p.gamepad { 5 } else { 4 }] }; }
    OK
}
/// DIDEVICEOBJECTINSTANCE
unsafe fn about_thing(t: &Thing, at: u32, p: *mut u8, wide: bool) -> Hr {
    let (size, c) = (*(p as *const u32) as usize, if wide { 520 } else { 260 });
    if size != 32 + c && size != 56 + c { return ARGUMENT }
    std::ptr::write_bytes(p.add(4), 0, size - 4);
    *(p.add(4) as *mut Guid) = t.guid;
    *(p.add(20) as *mut u32) = at;
    *(p.add(24) as *mut u32) = t.kind;
    *(p.add(28) as *mut u32) = if t.kind & 3 != 0 { facts::DIDOI_ASPECTPOSITION } else { 0 };
    name(p.add(32), &t.name, wide);
    OK
}

macro_rules! devices { ($name:ident $id:ident $wide:literal) => { face! { $name for Device: [facts::$id] {
    fn GetCapabilities(me, p: *mut u32) -> Hr {
        if p.is_null() { return POINTER }
        let size = *p;
        if size != 44 && size != 24 { return ARGUMENT }
        for i in 1..size as usize / 4 { *p.add(i) = 0; }
        let many = |k: u32| me.things.iter().filter(|t| t.kind & k != 0).count() as u32;
        (*p.add(1), *p.add(2), *p.add(3), *p.add(4), *p.add(5)) = (facts::DIDC_ATTACHED, me.is.kind(), many(3), many(PUSH), many(HAT));
        OK
    }
    fn EnumObjects(me, f: Back, with: usize, kinds: u32) -> Hr {
        if f == 0 { return ARGUMENT }
        let f: extern "win64" fn(*const u8, usize) -> i32 = std::mem::transmute(f);
        let size = if $wide { 576 } else { 316 };
        for (i, t) in me.things.iter().enumerate() {
            if kinds & 0xff != 0 && t.kind & kinds & 0xff == 0 { continue }
            let at = { let l = me.l.lock().unwrap(); l.slots.iter().find(|s| s.which == Some(i)).map_or(i as u32 * 4, |s| s.at) };
            let mut b = [0u32; 144];
            b[0] = size;
            about_thing(t, at, b.as_mut_ptr() as *mut u8, $wide);
            if f(b.as_ptr() as *const u8, with) == 0 { break }
        }
        OK
    }
    fn GetProperty(me, what: usize, p: *mut u32) -> Hr {
        if p.is_null() { return POINTER }
        let l = me.l.lock().unwrap();
        let i = me.of(&l, p);
        let v = p.add(4);
        match what {
            prop::ROOM => *v = l.room as u32,
            prop::RELATIVE => *v = l.relative as u32,
            prop::STEP => *v = 1,
            prop::RANGE | prop::PHYSICAL | prop::LOGICAL => { let Some(i) = i.filter(|i| me.things[*i].kind & 3 != 0) else { return NO_SUCH }; if me.things[i].kind & REL != 0 { (*v, *v.add(1)) = (i32::MIN as u32, i32::MAX as u32); } else { (*v, *v.add(1)) = (l.shown[i].least as u32, l.shown[i].most as u32); } }
            prop::DEAD => { let Some(i) = i else { return NO_SUCH }; *v = l.shown[i].dead; }
            prop::FULL => { let Some(i) = i else { return NO_SUCH }; *v = l.shown[i].full; }
            prop::NAME | prop::PRODUCT => name(v as *mut u8, &me.is.name(), true),
            prop::NUMBER => { let Is::Pad(p) = &me.is else { return NOT_DONE }; *v = if p.slot < 99 { p.slot as u32 } else { 0 }; }
            prop::KEY_NAME => { let Some(i) = i else { return NO_SUCH }; name(v as *mut u8, &me.things[i].name, true); }
            prop::WORD => { let Some(i) = i else { return NO_SUCH }; set_word(v as usize, l.words[i]); }
            prop::MAKE => { let Is::Pad(p) = &me.is else { return NOT_DONE }; *v = (p.product as u32) << 16 | p.vendor as u32; }
            _ => return NOT_DONE,
        }
        OK
    }
    fn SetProperty(me, what: usize, p: *const u32) -> Hr {
        if p.is_null() { return POINTER }
        let mut l = me.l.lock().unwrap();
        let (v, whole) = (p.add(4), *p.add(3) == facts::DIPH_DEVICE);
        if matches!(what, prop::ROOM | prop::RELATIVE) && l.taken { return TAKEN }
        let which: Vec<usize> = if whole { (0..me.things.len()).filter(|i| me.things[*i].kind & 3 != 0).collect() } else { match me.of(&l, p) { Some(i) => vec![i], None if matches!(what, prop::RANGE | prop::DEAD | prop::FULL | prop::WORD) => return NO_SUCH, None => Vec::new() } };
        match what {
            prop::ROOM => { l.room = (*v).min(65536) as usize; l.kept.clear(); }
            prop::RELATIVE => l.relative = *v != 0,
            prop::RANGE => { let (a, b) = (*v as i32, *v.add(1) as i32); if a > b { return ARGUMENT } for i in which { (l.shown[i].least, l.shown[i].most) = (a, b); } }
            prop::DEAD => for i in which { l.shown[i].dead = (*v).min(10000); },
            prop::FULL => for i in which { l.shown[i].full = (*v).min(10000); },
            // (the spring of a wheel, and how things are measured: nothing here differs by it)
            prop::SPRING | prop::MEASURED => return NO,
            prop::WORD => { let x = word(v as usize); for i in if whole { (0..me.things.len()).collect() } else { which } { l.words[i] = x; } }
            _ => return NOT_DONE,
        }
        OK
    }
    fn Acquire(me) -> Hr {
        let mut l = me.l.lock().unwrap();
        if l.taken { return NO }
        if l.slots.is_empty() { return ARGUMENT }
        match &me.is { Is::Pad(p) => { let Some((s, _)) = p.now() else { return LOST }; l.read = p.since(u64::MAX).1; for (i, t) in me.things.iter().enumerate() { l.was[i] = value(t, &p.axes, &s, &l.shown[i]); } l.pad = s; } i => { if !i.there() { return LOST } l.spot = pointer(); l.moved = [0; 2]; for w in &mut l.was { *w = 0; } } }
        l.taken = true;
        l.kept.clear();
        l.over = false;
        if l.event != 0 { me.watch.fetch_add(1, SeqCst); add(me.at(0) as *const Face); if run::thread(watching as *const () as usize, me.at(0), 0, |_| {}, |_| {}).is_err() { release(me.at(0) as *const Face); } }
        OK
    }
    fn Unacquire(me) -> Hr { let mut l = me.l.lock().unwrap(); me.watch.fetch_add(1, SeqCst); if std::mem::replace(&mut l.taken, false) { OK } else { NO } }
    fn GetDeviceState(me, size: u32, to: *mut u8) -> Hr {
        if to.is_null() { return POINTER }
        let mut l = me.l.lock().unwrap();
        if !l.taken { return NOT_TAKEN }
        if size != l.size { return ARGUMENT }
        let before = l.was.clone();
        if let Err(e) = me.catch_up(&mut l) { return e }
        std::ptr::write_bytes(to, 0, size as usize);
        for s in &l.slots {
            let v = match s.which { Some(i) => match me.things[i].from { From::Move(n) => l.moved[n as usize], _ if l.relative && me.things[i].kind & 3 != 0 => l.was[i] - before[i], _ => l.was[i] }, None if s.kind & HAT != 0 => -1, None => 0 };
            if s.kind & PUSH != 0 && s.kind & (3 | HAT) == 0 { *to.add(s.at as usize) = v as u8; } else { (to.add(s.at as usize) as *mut i32).write_unaligned(v); }
        }
        l.moved = [0; 2];
        OK
    }
    fn GetDeviceData(me, each: u32, to: *mut u8, n: *mut u32, flags: u32) -> Hr {
        if n.is_null() { return POINTER }
        let mut l = me.l.lock().unwrap();
        if !l.taken { return NOT_TAKEN }
        if l.room == 0 { return NOT_KEPT }
        if each as usize != 16 + long() && each != 16 { return ARGUMENT }
        if let Err(e) = me.catch_up(&mut l) { return e }
        let k = l.kept.len().min(*n as usize);
        if !to.is_null() { for (i, e) in l.kept.iter().take(k).enumerate() { let p = to.add(i * each as usize); *(p as *mut [u32; 4]) = [e.at, e.value as u32, e.when, e.n]; if each != 16 { set_word(p as usize + 16, e.word); } } }
        if flags & facts::DIGDD_PEEK == 0 { l.kept.drain(..k); }
        *n = k as u32;
        let over = l.over;
        if flags & facts::DIGDD_PEEK == 0 { l.over = false; }
        if over { NO } else { OK }
    }
    fn SetDataFormat(me, p: *const u32) -> Hr {
        if p.is_null() { return POINTER }
        let mut l = me.l.lock().unwrap();
        if l.taken { return TAKEN }
        // (each: where its id is, its place, which kinds it can be, which look of it)
        let each = 12 + long();
        if *p as usize != 20 + long() + if long() == 8 { 4 } else { 0 } || *p.add(1) as usize != each.next_multiple_of(long()) { return ARGUMENT }
        let (flags, size, n, list) = (*p.add(2), *p.add(3), *p.add(4) as usize, word(p as usize + if long() == 8 { 24 } else { 20 }));
        let (mut slots, mut used) = (Vec::with_capacity(n), vec![false; me.things.len()]);
        for i in 0..n {
            let e = list + i * *p.add(1) as usize;
            let (g, at, kind) = (word(e) as *const Guid, *((e + long()) as *const u32), *((e + long() + 4) as *const u32));
            let which = (0..me.things.len()).find(|j| { let t = &me.things[*j]; !used[*j] && (g.is_null() || *g == t.guid) && t.kind & kind & 0xff != 0 && (kind & 0xff_ff00 == 0xff_ff00 || kind & 0xff_ff00 == t.kind & 0xff_ff00) });
            if which.is_none() && kind & 0x8000_0000 == 0 { return ARGUMENT }
            if at as usize + if kind & 0xff & !0xc == 0 { 1 } else { 4 } > size as usize { return ARGUMENT }
            if let Some(j) = which { used[j] = true; }
            slots.push(Slot { at, kind: which.map_or(kind & 0xff, |j| me.things[j].kind & 0xff), which });
        }
        (l.slots, l.size, l.relative) = (slots, size, flags & facts::DIDF_RELAXIS != 0);
        OK
    }
    fn SetEventNotification(me, h: Handle) -> Hr { let mut l = me.l.lock().unwrap(); if l.taken { return TAKEN } l.event = h; OK }
    fn SetCooperativeLevel(me, window: Handle, how: u32) -> Hr { if how & 3 == 0 || how & 3 == 3 || how & 12 == 0 || how & 12 == 12 { return ARGUMENT } OK }
    fn GetObjectInfo(me, p: *mut u8, which: u32, how: u32) -> Hr {
        if p.is_null() { return POINTER }
        let l = me.l.lock().unwrap();
        let h = [0, 0, which, how];
        match me.of(&l, h.as_ptr()) { Some(i) => about_thing(&me.things[i], l.slots.iter().find(|s| s.which == Some(i)).map_or(i as u32 * 4, |s| s.at), p, $wide), None => NO_SUCH }
    }
    fn GetDeviceInfo(me, p: *mut u8) -> Hr { if p.is_null() { return POINTER } about(&me.is, p, $wide) }
    fn RunControlPanel(me, window: Handle, flags: u32) -> Hr { NOT_DONE }
    fn Initialize(me, module: usize, version: u32, g: *const Guid) -> Hr { NO }
    // (its shaking goes through XInput: here a controller says it can't, so nobody waits for it)
    fn CreateEffect(me, g: *const Guid, e: usize, out: *mut usize, outer: usize) -> Hr { if !out.is_null() { *out = 0; } NOT_DONE }
    fn EnumEffects(me, f: Back, with: usize, kinds: u32) -> Hr { OK }
    fn GetEffectInfo(me, p: usize, g: *const Guid) -> Hr { NO_SUCH }
    fn GetForceFeedbackState(me, out: *mut u32) -> Hr { NOT_DONE }
    fn SendForceFeedbackCommand(me, what: u32) -> Hr { NOT_DONE }
    fn EnumCreatedEffectObjects(me, f: Back, with: usize, flags: u32) -> Hr { OK }
    fn Escape(me, p: usize) -> Hr { NOT_DONE }
    fn Poll(me) -> Hr { let mut l = me.l.lock().unwrap(); if !l.taken { return NOT_TAKEN } match me.catch_up(&mut l) { Ok(_) => OK, Err(e) => e } }
    fn SendDeviceData(me, each: u32, p: usize, n: *mut u32, flags: u32) -> Hr { NOT_DONE }
    fn EnumEffectsInFile(me, file: usize, f: Back, with: usize, flags: u32) -> Hr { NOT_DONE }
    fn WriteEffectToFile(me, file: usize, n: u32, p: usize, flags: u32) -> Hr { NOT_DONE }
    fn BuildActionMap(me, p: usize, user: usize, flags: u32) -> Hr { NOT_DONE }
    fn SetActionMap(me, p: usize, user: usize, flags: u32) -> Hr { NOT_DONE }
    fn GetImageInfo(me, p: usize) -> Hr { NOT_DONE }
} } } }
devices!(DEVICE_W IID_IDirectInputDevice8W true);
devices!(DEVICE_A IID_IDirectInputDevice8A false);

struct Input(AtomicU64);
macro_rules! inputs { ($name:ident $id:ident $wide:literal $face:literal) => { face! { $name for Input: [facts::$id] {
    fn CreateDevice(me, g: *const Guid, out: *mut usize, outer: usize) -> Hr {
        if out.is_null() || g.is_null() { return POINTER }
        *out = 0;
        if me.0.load(SeqCst) == 0 { return NOT_READY }
        // (by the one it is, or by its make)
        match everything().into_iter().find(|i| i.guid() == *g || i.product() == *g) { Some(i) => { *out = make(new(i), [&DEVICE_W, &DEVICE_A]).given($face); OK } None => facts::DIERR_DEVICENOTREG }
    }
    fn EnumDevices(me, kind: u32, f: Back, with: usize, flags: u32) -> Hr {
        if f == 0 { return ARGUMENT }
        if me.0.load(SeqCst) == 0 { return NOT_READY }
        // (only ones that push back: none do here)
        if flags & facts::DIEDFL_FORCEFEEDBACK != 0 { return OK }
        let f: extern "win64" fn(*const u8, usize) -> i32 = std::mem::transmute(f);
        for i in everything() {
            let k = i.kind() & 0xff;
            if !match kind { facts::DI8DEVCLASS_ALL => true, facts::DI8DEVCLASS_DEVICE => false, facts::DI8DEVCLASS_POINTER => k == facts::DI8DEVTYPE_MOUSE, facts::DI8DEVCLASS_KEYBOARD => k == facts::DI8DEVTYPE_KEYBOARD, facts::DI8DEVCLASS_GAMECTRL => k >= facts::DI8DEVTYPE_JOYSTICK, n => n & 0xff == k } { continue }
            let mut b = [0u32; 275];
            b[0] = if $wide { 1100 } else { 580 };
            about(&i, b.as_mut_ptr() as *mut u8, $wide);
            if f(b.as_ptr() as *const u8, with) == 0 { break }
        }
        OK
    }
    fn GetDeviceStatus(me, g: *const Guid) -> Hr { if g.is_null() { return POINTER } if everything().iter().any(|i| i.guid() == *g) { OK } else { NO } }
    fn RunControlPanel(me, window: Handle, flags: u32) -> Hr { NOT_DONE }
    fn Initialize(me, module: usize, version: u32) -> Hr { if version < 0x800 { return OLDER } me.0.store(1, SeqCst); OK }
    fn FindDevice(me, g: *const Guid, name: usize, out: *mut Guid) -> Hr { NO_SUCH }
    fn EnumDevicesBySemantics(me, user: usize, p: usize, f: Back, with: usize, flags: u32) -> Hr { NOT_DONE }
    fn ConfigureDevices(me, f: Back, p: usize, flags: u32, with: usize) -> Hr { NOT_DONE }
} } } }
inputs!(INPUT_W IID_IDirectInput8W true 0);
inputs!(INPUT_A IID_IDirectInput8A false 1);

#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static Table)> { [&DEVICE_W, &DEVICE_A, &INPUT_W, &INPUT_A].into_iter().map(|t| (&[][..], t)).collect() }

pub fn class(c: &Guid) -> Option<Maker> { unsafe fn input(iid: *const Guid, out: *mut usize) -> Hr { hand(Input(AtomicU64::new(0)), [&INPUT_W, &INPUT_A], iid, out) } (*c == CLASS).then_some(input as Maker) }
win! {
    fn DirectInput8Create(module: usize, version: u32, iid: *const Guid, out: *mut usize, outer: usize) -> Hr { if out.is_null() { return POINTER } *out = 0; if version < 0x800 { return OLDER } hand(Input(AtomicU64::new(1)), [&INPUT_W, &INPUT_A], iid, out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_microsofts_numbers() {
        for (n, vk) in [(facts::DIK_ESCAPE, 0x1b), (facts::DIK_1, 0x31), (facts::DIK_0, 0x30), (facts::DIK_MINUS, 0xbd), (facts::DIK_EQUALS, 0xbb), (facts::DIK_BACK, 0x8), (facts::DIK_TAB, 0x9), (facts::DIK_Q, 0x51), (facts::DIK_P, 0x50), (facts::DIK_RETURN, 0xd), (facts::DIK_LCONTROL, 0xa2), (facts::DIK_A, 0x41), (facts::DIK_L, 0x4c), (facts::DIK_LSHIFT, 0xa0), (facts::DIK_Z, 0x5a), (facts::DIK_M, 0x4d), (facts::DIK_RSHIFT, 0xa1), (facts::DIK_MULTIPLY, 0x6a), (facts::DIK_LMENU, 0xa4), (facts::DIK_SPACE, 0x20), (facts::DIK_F1, 0x70), (facts::DIK_F10, 0x79), (facts::DIK_NUMPAD7, 0x67), (facts::DIK_NUMPAD0, 0x60), (facts::DIK_F12, 0x7b), (facts::DIK_RCONTROL, 0xa3), (facts::DIK_RMENU, 0xa5), (facts::DIK_UP, 0x26), (facts::DIK_LEFT, 0x25), (facts::DIK_DELETE, 0x2e), (facts::DIK_APPS, 0x5d)] { assert!(KEYS.contains(&(n as u8, vk)), "{n:#x}"); }
        // (and no other ones: each of the list is one of these or between two that follow each other)
        assert!(KEYS.windows(2).all(|k| k[0].0 < k[1].0));
    }

    #[test]
    fn axes_go_where_the_program_wants_them() {
        let s = Shown { least: -1000, most: 1000, dead: 1000, full: 9000 };
        assert_eq!([0.0, 0.05, 0.5, 0.54, 0.95, 1.0].map(|p| along(p, &s)), [-1000, -1000, 0, 0, 1000, 1000]);
        assert_eq!([0.0, 0.5, 1.0].map(|p| along(p, &Shown { least: 0, most: 65535, dead: 0, full: 10000 })), [0, 32767, 65535]);
    }

    #[test]
    fn a_controller_has_what_it_had_on_windows() {
        let a = |c, least, most| Axis { code: c, least, most };
        let mut p = Pad::test(0x45e, [0, 1, 3, 4].map(|c| a(c, -32768, 32767)).into_iter().chain([a(2, 0, 255), a(5, 0, 255), a(16, -1, 1), a(17, -1, 1)]).collect());
        p.keys = vec![0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b, 0x13c, 0x13d, 0x13e];
        let t = things(&p);
        assert_eq!(t.iter().filter(|t| t.kind & 3 != 0).map(|t| t.guid).collect::<Vec<_>>(), [X, Y, Z, RX, RY]);
        assert_eq!(t.iter().filter(|t| t.kind & PUSH != 0).count(), 10);
        assert_eq!(t.iter().filter(|t| t.kind & HAT != 0).count(), 1);
        let mut s = State::default();
        for (c, v) in [(2, 255), (16, 1), (17, -1)] { s.take(3, c, v); }
        let how = Shown { least: 0, most: 65535, dead: 0, full: 10000 };
        assert_eq!((value(&t[2], &p.axes, &s, &how), value(&t[15], &p.axes, &s, &how)), (65535, 4500));
    }
}
