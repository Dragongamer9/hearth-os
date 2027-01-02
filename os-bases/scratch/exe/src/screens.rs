//! The screens a program finds (user32's monitors and display modes): what a game asks before it opens a window, and what Direct3D's finished .dlls ask
//! without one. Linux itself says what's plugged in and how big it is. Where each screen is on the desktop and how big its text is only the desktop
//! knows: `set` is for whoever is connected to it (`user/`).

use std::sync::Mutex;

use crate::win::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Screen { pub name: String, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub hz: u32, pub dpi: u32, pub sizes: Vec<(i32, i32)> }

static FOUND: Mutex<Option<Vec<Screen>>> = Mutex::new(None);
/// The first one is the main one.
#[allow(dead_code)]
pub fn set(s: Vec<Screen>) { *FOUND.lock().unwrap() = Some(s); }
pub fn screens() -> Vec<Screen> { FOUND.lock().unwrap().get_or_insert_with(plugged_in).clone() }

/// What a screen says of itself (its EDID): name, how big, how often a second.
fn itself(e: &[u8]) -> Option<(String, i32, i32, u32)> {
    if e.len() < 128 || e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] { return None }
    let b = |i: usize| e[54 + i] as u32;
    let clock = (b(0) | b(1) << 8) * 10_000;
    let (w, no_w, h, no_h) = (b(2) | (b(4) & 0xf0) << 4, b(3) | (b(4) & 15) << 8, b(5) | (b(7) & 0xf0) << 4, b(6) | (b(7) & 15) << 8);
    if clock == 0 || w == 0 || h == 0 { return None }
    let all = (w + no_w) * (h + no_h);
    let name = [54, 72, 90, 108].into_iter().find(|o| e[*o..o + 4] == [0, 0, 0, 0xfc]).map_or_else(String::new, |o| String::from_utf8_lossy(&e[o + 5..o + 18]).trim_end_matches(['\n', ' ', '\0']).to_string());
    Some((name, w as i32, h as i32, (clock + all / 2) / all))
}

fn plugged_in() -> Vec<Screen> {
    let (mut out, mut x) = (Vec::<Screen>::new(), 0);
    let mut all: Vec<_> = std::fs::read_dir("/sys/class/drm").map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    // (a laptop's own screen first)
    all.sort_by_key(|p| (!p.to_string_lossy().contains("-eDP-"), p.clone()));
    for p in all {
        if std::fs::read_to_string(p.join("status")).is_ok_and(|s| s.trim() == "connected") {
            let mut sizes: Vec<(i32, i32)> = std::fs::read_to_string(p.join("modes")).unwrap_or_default().lines().filter_map(|l| { let (a, b) = l.split_once('x')?; Some((a.parse().ok()?, b.trim_end_matches('i').parse().ok()?)) }).collect();
            let (name, w, h, hz) = match (std::fs::read(p.join("edid")).ok().and_then(|e| itself(&e)), sizes.first()) { (Some(s), _) => s, (None, Some(s)) => (String::new(), s.0, s.1, 60), _ => continue };
            sizes.push((w, h));
            sizes.sort();
            sizes.dedup();
            out.push(Screen { name: if name.is_empty() { "Generic PnP Monitor".into() } else { name }, x, y: 0, w, h, hz, dpi: 96, sizes });
            x += w;
        }
    }
    // (a PC without one still has somewhere to draw, as Windows does)
    if out.is_empty() { out.push(Screen { name: "Generic Non-PnP Monitor".into(), x: 0, y: 0, w: 1920, h: 1080, hz: 60, dpi: 96, sizes: vec![(1280, 720), (1920, 1080)] }); }
    out
}

const FIRST: Handle = 0x10001;
fn of(h: Handle) -> Option<(usize, Screen)> { let i = h.checked_sub(FIRST)?; Some((i, screens().get(i)?.clone())) }
fn device(i: usize) -> String { format!("\\\\.\\DISPLAY{}", i + 1) }
fn by_name(n: &str) -> Option<(usize, Screen)> { let i = if n.is_empty() { 0 } else { n.to_uppercase().strip_prefix("\\\\.\\DISPLAY")?.parse::<usize>().ok()?.checked_sub(1)? }; Some((i, screens().get(i)?.clone())) }

/// Text in a place of a fixed size, what's left of it empty.
unsafe fn fixed<T: Copy + Default>(to: *mut u8, room: usize, t: &[T]) { let to = to as *mut T; for i in 0..room { to.add(i).write_unaligned(if i + 1 < room { t.get(i).copied().unwrap_or_default() } else { T::default() }); } }
/// The same for both ways of writing text: 2 bytes each letter, or 1.
unsafe fn write(to: *mut u8, room: usize, t: &str, wide: bool) { if wide { fixed(to, room, &w(t)) } else { fixed(to, room, t.as_bytes()) } }

unsafe fn about(h: Handle, to: *mut u8, wide: bool) -> i32 {
    let Some((i, s)) = of(h) else { set_error(1461); return 0 };
    let size = *(to as *const u32);
    if size < 40 { set_error(err::PARAMETER); return 0 }
    let p = to as *mut i32;
    for (k, v) in [s.x, s.y, s.x + s.w, s.y + s.h, s.x, s.y, s.x + s.w, s.y + s.h, (i == 0) as i32].into_iter().enumerate() { *p.add(1 + k) = v; }
    if size >= if wide { 104 } else { 72 } { write(to.add(40), 32, &device(i), wide); }
    1
}

/// DEVMODE: what comes before and between is text, so each place in it depends on how letters are written.
unsafe fn mode(name: String, n: u32, to: *mut u8, wide: bool) -> i32 {
    let Some((i, s)) = by_name(&name) else { set_error(err::PARAMETER); return 0 };
    // (-1 how it is now, -2 how it's set to be: the same, nobody changes it)
    let (w, h) = if n >= u32::MAX - 1 { (s.w, s.h) } else { match s.sizes.get(n as usize) { Some(s) => *s, None => { set_error(0); return 0 } } };
    let t = if wide { 64 } else { 32 };
    write(to, 32, &device(i), wide);
    let put = |at: usize, v: u32| (to.add(at) as *mut u32).write_unaligned(v);
    (to.add(t) as *mut u16).write_unaligned(0x401);
    (to.add(t + 2) as *mut u16).write_unaligned(0x401);
    put(t + 8, 0x20 | 0x80 | 0x4_0000 | 0x8_0000 | 0x10_0000 | 0x20_0000 | 0x40_0000);
    for (k, v) in [s.x as u32, s.y as u32, 0, 0].into_iter().enumerate() { put(t + 12 + k * 4, v); }
    let e = t * 2 + 38;
    (to.add(e) as *mut u16).write_unaligned(s.dpi as u16);
    for (k, v) in [32, w as u32, h as u32, 0, s.hz].into_iter().enumerate() { put(e + 2 + k * 4, v); }
    1
}

/// A program can't change how the desktop's screen is set: yes only to how it is already, and a game draws at its own size in its window.
unsafe fn change(name: String, m: *const u8, wide: bool) -> i32 {
    let Some((_, s)) = by_name(&name) else { return -5 };
    if m.is_null() { return 0 }
    let t = if wide { 64 } else { 32 };
    let get = |at: usize| (m.add(at) as *const u32).read_unaligned();
    let (has, e) = (get(t + 8), t * 2 + 38);
    let same = |bit: u32, at: usize, v: u32| has & bit == 0 || get(at) == v || (bit == 0x40_0000 && get(at) < 2);
    if same(0x4_0000, e + 2, 32) && same(0x8_0000, e + 6, s.w as u32) && same(0x10_0000, e + 10, s.h as u32) && same(0x40_0000, e + 18, s.hz) { 0 } else { -2 }
}

unsafe fn card(name: String, n: u32, to: *mut u8, wide: bool) -> i32 {
    let all = screens();
    let (i, of_screen) = if name.is_empty() { (n as usize, false) } else { match by_name(&name) { Some((i, _)) if n == 0 => (i, true), _ => return 0 } };
    let Some(s) = all.get(i) else { return 0 };
    let b = if wide { 2 } else { 1 };
    if *(to as *const u32) < 8 + 160 * b as u32 { set_error(err::PARAMETER); return 0 }
    write(to.add(4), 32, &if of_screen { format!("{}\\Monitor0", device(i)) } else { device(i) }, wide);
    write(to.add(4 + 32 * b), 128, if of_screen { &s.name } else { "Brackhorn display" }, wide);
    (to.add(4 + 160 * b) as *mut u32).write_unaligned(1 | if i == 0 && !of_screen { 4 } else { 0 });
    if *(to as *const u32) >= 8 + 416 * b as u32 { write(to.add(8 + 160 * b), 128, "", wide); write(to.add(8 + 288 * b), 128, "", wide); }
    1
}

fn nearest(x: i32, y: i32, how: u32) -> Handle {
    let all = screens();
    let far = |s: &Screen| { let d = |p: i32, a: i32, n: i32| (a - p).max(p - (a + n - 1)).max(0) as i64; d(x, s.x, s.w).pow(2) + d(y, s.y, s.h).pow(2) };
    let Some((i, s)) = all.iter().enumerate().min_by_key(|(_, s)| far(s)) else { return 0 };
    if far(s) == 0 || how == 2 { FIRST + i } else if how == 1 { FIRST } else { 0 }
}

const NO_WINDOW: u32 = 1400;
const NOT_SUPPORTED: u32 = 50;
type Each = extern "win64" fn(Handle, usize, *mut [i32; 4], isize) -> i32;

win! {
    fn EnumDisplayMonitors(dc: usize, inside: *const [i32; 4], f: Back, with: isize) -> i32 {
        let f: Each = std::mem::transmute(f);
        for (i, s) in screens().into_iter().enumerate() {
            let mut r = [s.x, s.y, s.x + s.w, s.y + s.h];
            if !inside.is_null() { let c = *inside; r = [r[0].max(c[0]), r[1].max(c[1]), r[2].min(c[2]), r[3].min(c[3])]; if r[0] >= r[2] || r[1] >= r[3] { continue } }
            if f(FIRST + i, dc, &mut r, with) == 0 { return 0 }
        }
        1
    }
    fn GetMonitorInfoW(h: Handle, to: *mut u8) -> i32 { about(h, to, true) }
    fn GetMonitorInfoA(h: Handle, to: *mut u8) -> i32 { about(h, to, false) }
    fn MonitorFromPoint(p: u64, how: u32) -> Handle { nearest(p as i32, (p >> 32) as i32, how) }
    fn MonitorFromRect(r: *const [i32; 4], how: u32) -> Handle { let r = *r; nearest(r[0] + (r[2] - r[0]) / 2, r[1] + (r[3] - r[1]) / 2, how) }
    fn EnumDisplaySettingsW(name: *const u16, n: u32, to: *mut u8) -> i32 { mode(wide(name), n, to, true) }
    fn EnumDisplaySettingsExW(name: *const u16, n: u32, to: *mut u8, how: u32) -> i32 { mode(wide(name), n, to, true) }
    fn EnumDisplaySettingsA(name: *const u8, n: u32, to: *mut u8) -> i32 { mode(narrow(name), n, to, false) }
    fn EnumDisplaySettingsExA(name: *const u8, n: u32, to: *mut u8, how: u32) -> i32 { mode(narrow(name), n, to, false) }
    fn ChangeDisplaySettingsW(m: *const u8, how: u32) -> i32 { change(String::new(), m, true) }
    fn ChangeDisplaySettingsA(m: *const u8, how: u32) -> i32 { change(String::new(), m, false) }
    fn ChangeDisplaySettingsExW(name: *const u16, m: *const u8, h: Handle, how: u32, with: usize) -> i32 { change(wide(name), m, true) }
    fn ChangeDisplaySettingsExA(name: *const u8, m: *const u8, h: Handle, how: u32, with: usize) -> i32 { change(narrow(name), m, false) }
    fn EnumDisplayDevicesW(name: *const u16, n: u32, to: *mut u8, how: u32) -> i32 { card(wide(name), n, to, true) }
    fn EnumDisplayDevicesA(name: *const u8, n: u32, to: *mut u8, how: u32) -> i32 { card(narrow(name), n, to, false) }
    fn GetDisplayConfigBufferSizes(how: u32, paths: *mut u32, modes: *mut u32) -> u32 { NOT_SUPPORTED }
    fn QueryDisplayConfig(how: u32, n: *mut u32, paths: usize, m: *mut u32, modes: usize, id: usize) -> u32 { NOT_SUPPORTED }
    fn DisplayConfigGetDeviceInfo(p: usize) -> u32 { NOT_SUPPORTED }

    // As long as there are no windows here at all, none is one: `user/` is asked first, and has these for real.
    fn IsWindow(h: Handle) -> i32 { 0 }
    fn GetClientRect(h: Handle, r: usize) -> i32 { set_error(NO_WINDOW); 0 }
    fn GetWindowRect(h: Handle, r: usize) -> i32 { set_error(NO_WINDOW); 0 }
    fn GetForegroundWindow() -> Handle { 0 }
    fn MonitorFromWindow(h: Handle, how: u32) -> Handle { if how == 0 { 0 } else { FIRST } }
    fn SetProcessDPIAware() -> i32 { 1 }
    fn SetRect(r: *mut [i32; 4], a: i32, b: i32, c: i32, d: i32) -> i32 { *r = [a, b, c, d]; 1 }
    fn OffsetRect(r: *mut [i32; 4], x: i32, y: i32) -> i32 { let o = *r; *r = [o[0] + x, o[1] + y, o[2] + x, o[3] + y]; 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_says_what_it_is() {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
        // 1920x1080 at 60: 148.5 MHz, 280 and 45 of nothing around it
        e[54..62].copy_from_slice(&[0x02, 0x3a, 0x80, 0x18, 0x71, 0x38, 0x2d, 0x40]);
        e[72..90].copy_from_slice(b"\0\0\0\xfc\0ROG Ally\n    ");
        assert_eq!(itself(&e), Some(("ROG Ally".into(), 1920, 1080, 60)));
        assert_eq!(itself(&e[..100]), None);
        assert_eq!(itself(&[0; 128]), None);
    }

    #[test]
    fn a_point_is_on_a_screen_or_near_one() {
        let s = |x, w| Screen { name: "x".into(), x, y: 0, w, h: 1000, hz: 60, dpi: 96, sizes: vec![(w, 1000)] };
        set(vec![s(0, 1000), s(1000, 500)]);
        assert_eq!((nearest(10, 10, 0), nearest(1000, 999, 0), nearest(1600, 10, 0), nearest(1600, 10, 1), nearest(1600, 10, 2)), (FIRST, FIRST + 1, 0, FIRST, FIRST + 1));
    }
}
