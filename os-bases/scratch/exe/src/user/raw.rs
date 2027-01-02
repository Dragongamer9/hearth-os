//! Raw input (WM_INPUT): what the mouse and the keyboard themselves say, before anything is made of it. A mouse says how far it went, also where a
//! pointer couldn't go any further. Only for the program in front: nobody here may listen from behind.

use std::collections::VecDeque;

use super::{exists, input, msg::{self, Raw}, us, Lock};
use crate::{facts, old, win::*};

pub const MOUSE: u16 = 2;
pub const KEYS: u16 = 6;
/// Our two devices, as a program is told of them.
const THE_MOUSE: usize = 0x1_0041;
const THE_KEYS: usize = 0x1_0043;
struct Reg { page: u16, usage: u16, flags: u32, to: usize }
static REGS: Lock<Vec<Reg>> = Lock::new(Vec::new());
static SAID: Lock<(usize, VecDeque<(usize, Vec<u8>)>)> = Lock::new((0x10, VecDeque::new()));
const NONE: u32 = u32::MAX;

fn long() -> usize { if old::on() { 4 } else { 8 } }
fn head() -> usize { 8 + 2 * long() }
/// Whether the program asked for what the mouse or the keyboard says, and how.
pub fn wants(usage: u16) -> Option<u32> { REGS.lock().iter().find(|r| r.page == 1 && r.usage == usage).map(|r| r.flags) }
/// It wants only this, and no messages made of it.
pub fn only(usage: u16) -> bool { wants(usage).is_some_and(|f| f & facts::RIDEV_EXMODEMASK == facts::RIDEV_NOLEGACY) }

fn mouse(buttons: u32, data: i32, x: i32, y: i32) -> Vec<u8> { [0, buttons | (data as u32 & 0xffff) << 16, 0, x as u32, y as u32, 0].iter().flat_map(|v| v.to_le_bytes()).collect() }
fn give(usage: u16, body: Vec<u8>) {
    let Some(to) = REGS.lock().iter().find(|r| r.page == 1 && r.usage == usage).map(|r| r.to) else { return };
    let to = if to != 0 { to } else { us(|u| if u.focus != 0 { u.focus } else { u.active }) };
    if !exists(to) || us(|u| u.active) == 0 { return }
    let (kind, device) = if usage == MOUSE { (facts::RIM_TYPEMOUSE, THE_MOUSE) } else { (facts::RIM_TYPEKEYBOARD, THE_KEYS) };
    let mut v: Vec<u8> = [kind, (head() + body.len()) as u32].iter().flat_map(|v| v.to_le_bytes()).collect();
    v.extend(&device.to_le_bytes()[..long()]);
    v.extend(&[0; 8][..long()]);
    v.extend(body);
    let id = { let mut s = SAID.lock(); s.0 = if s.0 > 0x7fff_0000 { 0x10 } else { s.0 + 1 }; let id = s.0; if s.1.len() == 4096 { s.1.pop_front(); } s.1.push_back((id, v)); id };
    msg::post(to, facts::WM_INPUT, facts::RIM_INPUT as usize, id as isize);
}
pub fn went(x: i32, y: i32) { if wants(MOUSE).is_some() { give(MOUSE, mouse(0, 0, x, y)); } }
pub fn hear(r: &Raw) {
    match r {
        Raw::Button(b, down) => {
            let (d, u) = match b { 0x110 => (facts::RI_MOUSE_LEFT_BUTTON_DOWN, facts::RI_MOUSE_LEFT_BUTTON_UP), 0x111 => (facts::RI_MOUSE_RIGHT_BUTTON_DOWN, facts::RI_MOUSE_RIGHT_BUTTON_UP), 0x112 => (facts::RI_MOUSE_MIDDLE_BUTTON_DOWN, facts::RI_MOUSE_MIDDLE_BUTTON_UP), 0x113 => (facts::RI_MOUSE_BUTTON_4_DOWN, facts::RI_MOUSE_BUTTON_4_UP), 0x114 => (facts::RI_MOUSE_BUTTON_5_DOWN, facts::RI_MOUSE_BUTTON_5_UP), _ => return };
            give(MOUSE, mouse(if *down { d } else { u }, 0, 0, 0));
        }
        Raw::Wheel(by, across) => give(MOUSE, mouse(if *across { facts::RI_MOUSE_HWHEEL } else { facts::RI_MOUSE_WHEEL }, *by, 0, 0)),
        Raw::Key { code, down, base, num, .. } => {
            let (scan, more, vk) = input::key(*code, *base, *num);
            let v = [scan as u16, if *down { facts::RI_KEY_MAKE } else { facts::RI_KEY_BREAK } as u16 | if more { facts::RI_KEY_E0 as u16 } else { 0 }, 0, vk as u16, if *down { super::n::WM_KEYDOWN } else { super::n::WM_KEYUP } as u16, 0, 0, 0];
            give(KEYS, v.iter().flat_map(|v| v.to_le_bytes()).collect());
        }
        _ => {}
    }
}
/// Copies what fits, the way all of these do: no room asked about says how much it takes.
unsafe fn out(v: &[u8], to: *mut u8, n: *mut u32) -> u32 {
    if to.is_null() { *n = v.len() as u32; return 0 }
    if (*n as usize) < v.len() { *n = v.len() as u32; set_error(122); return NONE }
    std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len());
    v.len() as u32
}
unsafe fn about(device: usize, what: u32, p: *mut u8, n: *mut u32, wide_ones: bool) -> u32 {
    if n.is_null() || !matches!(device, THE_MOUSE | THE_KEYS) { set_error(if n.is_null() { err::PARAMETER } else { err::HANDLE }); return NONE }
    let mouse = device == THE_MOUSE;
    match what {
        facts::RIDI_DEVICENAME => {
            let t = if mouse { "\\\\?\\HID#Mouse" } else { "\\\\?\\HID#Keyboard" };
            let len = t.len() as u32 + 1;
            if p.is_null() { *n = len; return 0 }
            if *n < len { *n = len; set_error(122); return NONE }
            if wide_ones { put(&w(t), p as *mut u16, len as usize); } else { put(t.as_bytes(), p, len as usize); }
            len
        }
        // (five buttons and a wheel that also goes sideways; a keyboard with the keys they all have)
        facts::RIDI_DEVICEINFO => { let v: [u32; 8] = if mouse { [32, facts::RIM_TYPEMOUSE, 0, 5, 0, 1, 0, 0] } else { [32, facts::RIM_TYPEKEYBOARD, 4, 0, 1, 12, 3, 104] }; out(&v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(), p, n) }
        facts::RIDI_PREPARSEDDATA => { *n = 0; 0 }
        _ => { set_error(err::PARAMETER); NONE }
    }
}

win! {
    fn RegisterRawInputDevices(p: *const u8, n: u32, size: u32) -> i32 {
        let each = 8 + long();
        if p.is_null() || n == 0 || size as usize != each { set_error(err::PARAMETER); return 0 }
        let all: Vec<Reg> = (0..n as usize).map(|i| { let p = p.add(i * each); Reg { page: *(p as *const u16), usage: *(p.add(2) as *const u16), flags: *(p.add(4) as *const u32), to: crate::com::word(p as usize + 8) } }).collect();
        if all.iter().any(|r| r.flags & facts::RIDEV_REMOVE != 0 && r.to != 0 || r.flags & facts::RIDEV_INPUTSINK != 0 && r.to == 0) { set_error(err::PARAMETER); return 0 }
        { let mut regs = REGS.lock(); for r in all { regs.retain(|x| (x.page, x.usage) != (r.page, r.usage)); if r.flags & facts::RIDEV_REMOVE == 0 { regs.push(r); } } }
        super::hold::settle();
        1
    }
    fn GetRegisteredRawInputDevices(p: *mut u8, n: *mut u32, size: u32) -> u32 {
        let each = 8 + long();
        if n.is_null() || size as usize != each { set_error(err::PARAMETER); return NONE }
        let regs = REGS.lock();
        if p.is_null() || (*n as usize) < regs.len() { *n = regs.len() as u32; if p.is_null() { return 0 } set_error(122); return NONE }
        for (i, r) in regs.iter().enumerate() { let p = p.add(i * each); *(p as *mut [u16; 2]) = [r.page, r.usage]; *(p.add(4) as *mut u32) = r.flags; crate::com::set_word(p as usize + 8, r.to); }
        regs.len() as u32
    }
    fn GetRawInputData(h: usize, what: u32, p: *mut u8, n: *mut u32, size: u32) -> u32 {
        if n.is_null() || size as usize != head() || !matches!(what, facts::RID_INPUT | facts::RID_HEADER) { set_error(err::PARAMETER); return NONE }
        let Some(v) = SAID.lock().1.iter().find(|x| x.0 == h).map(|x| x.1.clone()) else { set_error(err::HANDLE); return NONE };
        out(if what == facts::RID_HEADER { &v[..head()] } else { &v }, p, n)
    }
    fn GetRawInputBuffer(p: *mut u8, n: *mut u32, size: u32) -> u32 {
        if n.is_null() || size as usize != head() { set_error(err::PARAMETER); return NONE }
        let (mut at, mut many) = (0usize, 0);
        while let Some(m) = msg::next(0, facts::WM_INPUT, facts::WM_INPUT, false, false) {
            let Some(v) = SAID.lock().1.iter().find(|x| x.0 == m.b as usize).map(|x| x.1.clone()) else { msg::next(0, facts::WM_INPUT, facts::WM_INPUT, true, false); continue };
            if p.is_null() { *n = v.len() as u32; return 0 }
            if at + v.len() > *n as usize { if many == 0 { *n = v.len() as u32; set_error(122); return NONE } break }
            std::ptr::copy_nonoverlapping(v.as_ptr(), p.add(at), v.len());
            at += v.len().next_multiple_of(long());
            many += 1;
            msg::next(0, facts::WM_INPUT, facts::WM_INPUT, true, false);
        }
        if p.is_null() { *n = 0; }
        many
    }
    fn GetRawInputDeviceList(p: *mut u8, n: *mut u32, size: u32) -> u32 {
        let each = 2 * long();
        if n.is_null() || size as usize != each { set_error(err::PARAMETER); return NONE }
        if p.is_null() { *n = 2; return 0 }
        if *n < 2 { *n = 2; set_error(122); return NONE }
        for (i, (h, k)) in [(THE_MOUSE, facts::RIM_TYPEMOUSE), (THE_KEYS, facts::RIM_TYPEKEYBOARD)].into_iter().enumerate() { crate::com::set_word(p as usize + i * each, h); crate::com::set_word(p as usize + i * each + long(), k as usize); }
        2
    }
    fn GetRawInputDeviceInfoW(h: usize, what: u32, p: *mut u8, n: *mut u32) -> u32 { about(h, what, p, n, true) }
    fn GetRawInputDeviceInfoA(h: usize, what: u32, p: *mut u8, n: *mut u32) -> u32 { about(h, what, p, n, false) }
    fn DefRawInputProc(p: usize, n: i32, size: u32) -> isize { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_laid_out_as_microsoft_has_it() {
        let s = |n: &str| facts::STRUCTS.iter().find(|s| s.0 == n).unwrap();
        let at = |n: &str, p: &str| s(n).3.iter().find(|x| x.0 == p).map(|x| (x.1, x.2)).unwrap();
        assert_eq!((s("RAWINPUTHEADER").1, s("RAWINPUTHEADER").2, s("RAWINPUT").1, s("RAWINPUT").2), (24, 16, 48, 40));
        assert_eq!((at("RAWMOUSE", "lLastX"), at("RAWMOUSE", "lLastY"), at("RAWMOUSE_0_0", "usButtonData"), at("RAWMOUSE", "Anonymous")), ((12, 12), (16, 16), (2, 2), (4, 4)));
        assert_eq!((at("RAWKEYBOARD", "Flags"), at("RAWKEYBOARD", "VKey"), at("RAWKEYBOARD", "Message"), s("RAWKEYBOARD").1), ((2, 2), (6, 6), (8, 8), 16));
        assert_eq!((s("RAWINPUTDEVICE").1, s("RAWINPUTDEVICE").2, s("RAWINPUTDEVICELIST").1, s("RAWINPUTDEVICELIST").2, s("RID_DEVICE_INFO").1), (16, 12, 16, 8, 32));
        assert_eq!(mouse(facts::RI_MOUSE_WHEEL, -120, 3, -4), [0, 0, 0, 0, 0, 4, 0x88, 0xff, 0, 0, 0, 0, 3, 0, 0, 0, 0xfc, 0xff, 0xff, 0xff, 0, 0, 0, 0]);
    }
}
