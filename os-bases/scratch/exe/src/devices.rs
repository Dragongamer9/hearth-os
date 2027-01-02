//! What games ask about devices before they play: raw mice and keyboards, what's plugged in, the screen's colors, old music devices, and not to sleep. Where
//! there's nothing behind it yet it says no the way Windows does, and games go on without it or another way: none of these says yes and does nothing.

use crate::{k32, win::*};

const NOT_SUPPORTED: u32 = 50;
const NO_MORE: u32 = 259;
/// MMSYSERR_BADDEVICEID: there's no such device. (none of these are: see midiOutGetNumDevs in sound/wave.rs)
const NO_DEVICE: u32 = 2;

win! {
    // Raw input (mouse and keys as the hardware says them): none yet, so games take the mouse from its messages.
    fn GetRawInputDeviceList(list: usize, n: *mut u32, size: u32) -> u32 { if n.is_null() { set_error(err::PARAMETER); return u32::MAX } *n = 0; 0 }
    fn RegisterRawInputDevices(list: usize, n: u32, size: u32) -> i32 { set_error(NOT_SUPPORTED); 0 }
    fn GetRegisteredRawInputDevices(list: usize, n: *mut u32, size: u32) -> u32 { *n = 0; 0 }
    fn GetRawInputData(h: Handle, what: u32, to: usize, n: *mut u32, head: u32) -> u32 { set_error(err::HANDLE); u32::MAX }
    fn GetRawInputBuffer(to: usize, n: *mut u32, head: u32) -> u32 { *n = 0; 0 }
    fn GetRawInputDeviceInfoA(h: Handle, what: u32, to: usize, n: *mut u32) -> u32 { set_error(err::HANDLE); u32::MAX }
    fn GetRawInputDeviceInfoW(h: Handle, what: u32, to: usize, n: *mut u32) -> u32 { set_error(err::HANDLE); u32::MAX }

    // Being told of what's plugged in (controllers are looked for again by XInput and DirectInput themselves).
    fn RegisterDeviceNotificationW(to: Handle, what: usize, how: u32) -> Handle { set_error(NOT_SUPPORTED); 0 }
    fn RegisterDeviceNotificationA(to: Handle, what: usize, how: u32) -> Handle { set_error(NOT_SUPPORTED); 0 }
    fn UnregisterDeviceNotification(h: Handle) -> i32 { set_error(err::HANDLE); 0 }
    // setupapi: a list of devices, which has none.
    fn SetupDiGetClassDevsA(class: usize, which: usize, h: Handle, how: u32) -> Handle { k32::HEAP }
    fn SetupDiGetClassDevsW(class: usize, which: usize, h: Handle, how: u32) -> Handle { k32::HEAP }
    fn SetupDiDestroyDeviceInfoList(l: Handle) -> i32 { 1 }
    fn SetupDiEnumDeviceInfo(l: Handle, i: u32, to: usize) -> i32 { set_error(NO_MORE); 0 }
    fn SetupDiEnumDeviceInterfaces(l: Handle, d: usize, class: usize, i: u32, to: usize) -> i32 { set_error(NO_MORE); 0 }

    // The screen's colors and its profile are the desktop's.
    fn GetDeviceGammaRamp(dc: usize, to: usize) -> i32 { set_error(NOT_SUPPORTED); 0 }
    fn SetDeviceGammaRamp(dc: usize, from: usize) -> i32 { set_error(NOT_SUPPORTED); 0 }
    fn GetICMProfileW(dc: usize, n: *mut u32, to: *mut u16) -> i32 { set_error(err::NOT_FOUND); 0 }
    fn GetICMProfileA(dc: usize, n: *mut u32, to: *mut u8) -> i32 { set_error(err::NOT_FOUND); 0 }

    // (0: it couldn't be asked for, which is true: the desktop isn't told yet)
    fn SetThreadExecutionState(what: u32) -> u32 { 0 }
    // SYSTEM_POWER_STATUS: plugged in, what the battery is like, how full, a flag, seconds left, seconds when full.
    fn GetSystemPowerStatus(to: *mut u8) -> i32 {
        let read = |p: &std::path::Path, n: &str| std::fs::read_to_string(p.join(n)).map(|t| t.trim().to_string()).unwrap_or_default();
        let (mut plug, mut full) = (255u8, None);
        for d in std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().map(|d| d.path()) {
            match read(&d, "type").as_str() { "Mains" => plug = (read(&d, "online") == "1") as u8, "Battery" if read(&d, "scope") != "Device" => full = read(&d, "capacity").parse::<u8>().ok().map(|n| (n.min(100), read(&d, "status") == "Charging")), _ => {} }
        }
        if full.is_none() && plug == 255 { plug = 1; }
        *to = plug;
        *to.add(1) = match full { None => 128, Some((n, c)) => (if n > 66 { 1 } else if n < 5 { 4 } else if n < 33 { 2 } else { 0 }) | if c { 8 } else { 0 } };
        *to.add(2) = full.map_or(255, |f| f.0);
        *to.add(3) = 0;
        (*(to.add(4) as *mut u32), *(to.add(8) as *mut u32)) = (u32::MAX, u32::MAX);
        1
    }

    // dbghelp: where a program's own headers are, and no names for what's in it (games ask when they write down a mistake).
    fn ImageNtHeader(base: usize) -> usize { if base == 0 || *(base as *const u16) != 0x5a4d { set_error(err::PARAMETER); return 0 } base + *((base + 0x3c) as *const u32) as usize }
    fn SymInitialize(h: Handle, path: usize, all: i32) -> i32 { set_error(NOT_SUPPORTED); 0 }
    fn SymCleanup(h: Handle) -> i32 { set_error(err::HANDLE); 0 }
    fn GetLogicalProcessorInformationEx(what: u32, to: usize, n: *mut u32) -> i32 { set_error(NOT_SUPPORTED); 0 }

    // Music played by the sound card itself (MIDI): no card does any more, and there's no stand-in for it yet.
    fn midiOutOpen(h: usize, n: u32, f: usize, with: usize, how: u32) -> u32 { NO_DEVICE }
    fn midiInOpen(h: usize, n: u32, f: usize, with: usize, how: u32) -> u32 { NO_DEVICE }
    fn midiStreamOpen(h: usize, n: *mut u32, many: u32, f: usize, with: usize, how: u32) -> u32 { NO_DEVICE }
    fn midiOutGetDevCapsA(n: usize, to: usize, size: u32) -> u32 { NO_DEVICE }
    fn midiOutGetDevCapsW(n: usize, to: usize, size: u32) -> u32 { NO_DEVICE }
    fn midiInGetDevCapsA(n: usize, to: usize, size: u32) -> u32 { NO_DEVICE }
    fn midiInGetDevCapsW(n: usize, to: usize, size: u32) -> u32 { NO_DEVICE }
    fn midiOutGetErrorTextA(e: u32, to: *mut u8, n: u32) -> u32 { put(b"There's no such music device.", to, n as usize); 0 }
    fn midiOutGetErrorTextW(e: u32, to: *mut u16, n: u32) -> u32 { put(&w("There's no such music device."), to, n as usize); 0 }
}
