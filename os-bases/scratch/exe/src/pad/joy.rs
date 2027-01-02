//! winmm's joysticks (joyGetPosEx and its like), the oldest way: the same axes and buttons DirectInput shows, by number.

use std::sync::Arc;

use super::{all, dinput::{self, Shown, Thing}, Pad, State};
use crate::{com::{place, Guid, Low}, facts::{self, *}, win::*};

/// As many as Windows says there can be.
const MOST: usize = 16;
/// The hat when nobody pushes it: all of its 16 bits (JOYINFOEX's page calls it JOY_POVCENTERED).
const CENTERED: u32 = 0xffff;
const HOW: Shown = Shown { least: 0, most: 65535, dead: 0, full: 10000 };
fn pad(n: u32) -> Option<Arc<Pad>> { all().into_iter().find(|p| p.number == n as usize) }

/// What each of the six axes is, as Windows hands them out: the fourth is the one around Z, or else around Y; the fifth and the sixth are those around X and Y.
fn axes(t: &[Thing]) -> [Option<&Thing>; 6] {
    let of = |g: Guid| t.iter().find(|t| t.guid == g && t.kind & DIDFT_ABSAXIS != 0);
    let (rx, ry, rz) = (of(GUID_RxAxis), of(GUID_RyAxis), of(GUID_RzAxis));
    [of(GUID_XAxis), of(GUID_YAxis), of(GUID_ZAxis), rz.or(ry), rx, if rz.is_some() { ry } else { None }]
}
struct Now { axes: [u32; 6], buttons: u32, hat: u32 }
fn now(p: &Pad, s: &State) -> Now {
    let t = dinput::things(p);
    let v = |t: &Thing| dinput::value(t, &p.axes, s, &HOW);
    let buttons = t.iter().filter(|t| t.kind & DIDFT_PSHBUTTON != 0).take(32).enumerate().map(|(i, t)| ((v(t) != 0) as u32) << i).sum();
    let hat = t.iter().find(|t| t.kind & DIDFT_POV != 0).map_or(-1, v);
    Now { axes: axes(&t).map(|a| a.map_or(0, |a| v(a) as u32)), buttons, hat: if hat < 0 { CENTERED } else { hat as u32 } }
}
fn read(n: u32) -> Result<(Arc<Pad>, State), u32> {
    if n as usize >= MOST { return Err(JOYERR_PARMS) }
    let p = pad(n).ok_or(JOYERR_UNPLUGGED)?;
    let s = p.now().ok_or(JOYERR_UNPLUGGED)?.0;
    Ok((p, s))
}
/// JOYCAPS, for both ways of writing texts.
unsafe fn about(n: usize, out: usize, size: u32, of: &str) -> u32 {
    let Some(whole) = facts::STRUCTS.iter().find(|s| s.0 == of).map(|s| s.1) else { return JOYERR_PARMS };
    if n as u32 as usize >= MOST || out == 0 || size as usize != whole { return JOYERR_PARMS }
    let Some(p) = pad(n as u32) else { return JOYERR_UNPLUGGED };
    let (b, t) = (Low::room(whole), dinput::things(&p));
    let at = |part: &str| b.at() + place(of, part);
    let four = |part: &str, v: u32| (at(part) as *mut u32).write_unaligned(v);
    *(at("wMid") as *mut u16) = p.vendor;
    *(at("wPid") as *mut u16) = p.product;
    if of.ends_with('W') { let v = w(&p.name); put(&v[..v.len().min(31)], at("szPname") as *mut u16, 32); } else { let v: Vec<u8> = p.name.bytes().filter(u8::is_ascii).take(31).collect(); put(&v, at("szPname") as *mut u8, 32); }
    let a = axes(&t);
    for (i, part) in ["wXmax", "wYmax", "wZmax", "wRmax", "wUmax", "wVmax"].into_iter().enumerate() { if a[i].is_some() { four(part, HOW.most as u32); } }
    let has = |i: usize, c: u32| if a[i].is_some() { c } else { 0 };
    let hat = if t.iter().any(|t| t.kind & DIDFT_POV != 0) { JOYCAPS_HASPOV | JOYCAPS_POV4DIR } else { 0 };
    four("wCaps", has(2, JOYCAPS_HASZ) | has(3, JOYCAPS_HASR) | has(4, JOYCAPS_HASU) | has(5, JOYCAPS_HASV) | hat);
    four("wNumButtons", t.iter().filter(|t| t.kind & DIDFT_PSHBUTTON != 0).count().min(32) as u32);
    for (part, v) in [("wPeriodMin", 10), ("wPeriodMax", 1000), ("wMaxAxes", 6), ("wMaxButtons", 32), ("wNumAxes", a.iter().flatten().count() as u32)] { four(part, v); }
    std::ptr::copy_nonoverlapping(b.at() as *const u8, out as *mut u8, whole);
    JOYERR_NOERROR
}

win! {
    fn joyGetNumDevs() -> u32 { MOST as u32 }
    fn joyGetDevCapsW(n: usize, out: usize, size: u32) -> u32 { about(n, out, size, "JOYCAPSW") }
    fn joyGetDevCapsA(n: usize, out: usize, size: u32) -> u32 { about(n, out, size, "JOYCAPSA") }
    fn joyGetPos(n: u32, out: *mut [u32; 4]) -> u32 {
        if out.is_null() { return JOYERR_PARMS }
        match read(n) { Ok((p, s)) => { let v = now(&p, &s); *out = [v.axes[0], v.axes[1], v.axes[2], v.buttons & 15]; JOYERR_NOERROR } Err(e) => e }
    }
    fn joyGetPosEx(n: u32, out: *mut u32) -> u32 {
        // (size, what's asked for, the six axes, buttons, the one that's pressed, the hat)
        if out.is_null() || *out < 52 { return JOYERR_PARMS }
        let (p, s) = match read(n) { Ok(x) => x, Err(e) => return e };
        let (v, asked) = (now(&p, &s), *out.add(1));
        for (i, f) in [JOY_RETURNX, JOY_RETURNY, JOY_RETURNZ, JOY_RETURNR, JOY_RETURNU, JOY_RETURNV].into_iter().enumerate() { if asked & f != 0 { *out.add(2 + i) = v.axes[i]; } }
        if asked & JOY_RETURNBUTTONS != 0 { *out.add(8) = v.buttons; *out.add(9) = if v.buttons == 0 { 0 } else { v.buttons.trailing_zeros() + 1 }; }
        if asked & (JOY_RETURNPOV | JOY_RETURNPOVCTS) != 0 { *out.add(10) = v.hat; }
        JOYERR_NOERROR
    }
    fn joyConfigChanged(flags: u32) -> u32 { if flags == 0 { JOYERR_NOERROR } else { JOYERR_PARMS } }
}
