//! What games ask about devices before they play: what's plugged in, the screen's colors, old music devices, and not to sleep. Where
//! there's nothing behind it yet it says no the way Windows does, and games go on without it or another way: none of these says yes and does nothing.

use crate::{k32, sync, win::*};

const NOT_SUPPORTED: u32 = 50;
const NO_MORE: u32 = 259;
/// MMSYSERR_BADDEVICEID: there's no such device. (none of these are: see midiOutGetNumDevs in sound/wave.rs)
const NO_DEVICE: u32 = 2;
const NO_HANDLE: u32 = 5;
/// Whether a handle is this very program.
unsafe fn own(h: Handle) -> bool { let yes = h == BAD || k32::GetProcessId(h) == std::process::id(); if !yes { set_error(NOT_SUPPORTED); } yes }

win! {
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
    // (nothing was ever opened, so there's nothing these could be asked of)
    fn midiOutPrepareHeader(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiOutUnprepareHeader(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiOutLongMsg(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiStreamOut(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiStreamProperty(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiInPrepareHeader(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiInUnprepareHeader(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiInAddBuffer(h: usize, p: usize, n: u32) -> u32 { NO_HANDLE }
    fn midiOutReset(h: usize) -> u32 { NO_HANDLE }
    fn midiOutClose(h: usize) -> u32 { NO_HANDLE }
    fn midiStreamClose(h: usize) -> u32 { NO_HANDLE }
    fn midiStreamPause(h: usize) -> u32 { NO_HANDLE }
    fn midiStreamRestart(h: usize) -> u32 { NO_HANDLE }
    fn midiStreamStop(h: usize) -> u32 { NO_HANDLE }
    fn midiInReset(h: usize) -> u32 { NO_HANDLE }
    fn midiInClose(h: usize) -> u32 { NO_HANDLE }
    fn midiInStart(h: usize) -> u32 { NO_HANDLE }
    fn midiInStop(h: usize) -> u32 { NO_HANDLE }
    fn midiOutShortMsg(h: usize, m: u32) -> u32 { NO_HANDLE }
    fn midiOutSetVolume(h: usize, v: u32) -> u32 { NO_HANDLE }
    fn midiOutGetVolume(h: usize, v: *mut u32) -> u32 { NO_HANDLE }
    // (a CD in its drive that plays music by itself: MCIERR_DEVICE_NOT_INSTALLED)
    fn mciSendCommandW(d: u32, m: u32, how: usize, p: usize) -> u32 { 306 }
    fn mciSendCommandA(d: u32, m: u32, how: usize, p: usize) -> u32 { 306 }

    // Memory of a program: only its own.
    fn VirtualAllocEx(h: Handle, at: usize, size: usize, how: u32, p: u32) -> usize { if own(h) { k32::VirtualAlloc(at, size, how, p) } else { 0 } }
    fn VirtualFreeEx(h: Handle, at: usize, size: usize, how: u32) -> i32 { if own(h) { k32::VirtualFree(at, size, how) } else { 0 } }
    fn VirtualProtectEx(h: Handle, at: usize, size: usize, p: u32, was: *mut u32) -> i32 { if own(h) { k32::VirtualProtect(at, size, p, was) } else { 0 } }
    // GROUP_AFFINITY: which processors, and of which group (there's only the first)
    fn SetThreadGroupAffinity(h: Handle, new: *const usize, was: *mut usize) -> i32 {
        if *(new.add(1) as *const u16) != 0 { set_error(err::PARAMETER); return 0 }
        let old = crate::more::SetThreadAffinityMask(h, *new);
        if old != 0 && !was.is_null() { *was = old; std::ptr::write_bytes(was.add(1) as *mut u8, 0, 12); }
        (old != 0) as i32
    }
    fn SignalObjectAndWait(a: Handle, b: Handle, ms: u32, alert: i32) -> u32 {
        if sync::SetEvent(a) == 0 && sync::ReleaseSemaphore(a, 1, std::ptr::null_mut()) == 0 && sync::ReleaseMutex(a) == 0 { return u32::MAX }
        sync::WaitForSingleObjectEx(b, ms, alert)
    }
    fn SymGetLineFromAddr64(h: Handle, at: u64, off: *mut u32, line: usize) -> i32 { set_error(err::HANDLE); 0 }
    fn SymGetSymFromAddr64(h: Handle, at: u64, off: *mut u64, sym: usize) -> i32 { set_error(err::HANDLE); 0 }
    // MODULEINFO: where it is, how big, and where it begins
    fn GetModuleInformation(h: Handle, m: usize, to: *mut u32, n: u32) -> i32 {
        let Some((base, _)) = crate::pe::module_at(m).filter(|x| x.0 == m && own(h)) else { set_error(err::HANDLE); return 0 };
        let head = base + *((base + 0x3c) as *const u32) as usize;
        let (begin, size) = (*((head + 0x28) as *const u32), *((head + 0x50) as *const u32));
        let begin = if begin == 0 { 0 } else { base + begin as usize };
        let short = crate::old::on();
        if (n as usize) < if short { 12 } else { 24 } { set_error(err::ROOM); return 0 }
        if short { *(to as *mut [u32; 3]) = [base as u32, size, begin as u32]; } else { *(to as *mut [usize; 3]) = [base, size as usize, begin]; }
        1
    }
    fn K32GetModuleInformation(h: Handle, m: usize, to: *mut u32, n: u32) -> i32 { GetModuleInformation(h, m, to, n) }
}
