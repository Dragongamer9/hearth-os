//! Three words to the hardware: `dmidecode -t memory` (what the board says of its memory slots, for the Task Manager), `ethtool CARD` and
//! `ethtool -s CARD wol g` (a network card that wakes the PC), `hdparm -S N DRIVE` (when a hard drive stops spinning). Root's helpers
//! call them.

use crate::{Bad, R};
use std::os::fd::AsRawFd;

// ------------------------------------------------------------------ the memory slots (SMBIOS, type 17)

fn memory(table: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i + 4 <= table.len() {
        let (kind, len) = (table[i], table[i + 1] as usize);
        if len < 4 || i + len > table.len() {
            break;
        }
        let d = &table[i..i + len];
        // Its words come after it, each ended by a zero, the last by two.
        let mut end = i + len;
        while end + 1 < table.len() && (table[end] != 0 || table[end + 1] != 0) {
            end += 1;
        }
        let words: Vec<&[u8]> = table[i + len..end.min(table.len())].split(|b| *b == 0).collect();
        let word = |at: usize| d.get(at).and_then(|n| words.get((*n as usize).checked_sub(1)?)).map(|w| String::from_utf8_lossy(w).trim().to_string()).unwrap_or_default();
        let n16 = |at: usize| d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).unwrap_or(0);
        let n32 = |at: usize| d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
        if kind == 17 {
            let size = match n16(0x0C) {
                0 => "No Module Installed".into(),
                0xFFFF => "Unknown".into(),
                0x7FFF => format!("{} GB", (n32(0x1C) & 0x7FFF_FFFF) / 1024),
                s if s & 0x8000 != 0 => format!("{} kB", s & 0x7FFF),
                s if s % 1024 == 0 => format!("{} GB", s / 1024),
                s => format!("{s} MB"),
            };
            let speed = |at: usize, more: usize| match n16(at) {
                0 => "Unknown".into(),
                0xFFFF => format!("{} MT/s", n32(more) & 0x7FFF_FFFF),
                s => format!("{s} MT/s"),
            };
            let what = match d.get(0x12).copied().unwrap_or(2) {
                0x12 => "DDR",
                0x13 => "DDR2",
                0x18 => "DDR3",
                0x1A => "DDR4",
                0x1B => "LPDDR",
                0x1C => "LPDDR2",
                0x1D => "LPDDR3",
                0x1E => "LPDDR4",
                0x20 => "HBM",
                0x21 => "HBM2",
                0x22 => "DDR5",
                0x23 => "LPDDR5",
                0x24 => "HBM3",
                1 => "Other",
                _ => "Unknown",
            };
            out += &format!("Memory Device\n\tSize: {size}\n\tLocator: {}\n\tType: {what}\n\tSpeed: {}\n\tManufacturer: {}\n\tConfigured Memory Speed: {}\n\n", word(0x10), speed(0x15, 0x54), word(0x17), speed(0x20, 0x58));
        }
        if kind == 127 {
            break;
        }
        i = end + 2;
    }
    out
}

pub fn dmidecode(args: &[String]) -> R {
    if crate::option(args, &["-t", "--type"]).as_deref() != Some("memory") {
        return Err("dmidecode -t memory".into());
    }
    let t = std::fs::read("/sys/firmware/dmi/tables/DMI").map_err(|e| format!("this PC doesn't say what's in it: {e}"))?;
    print!("{}", memory(&t));
    Ok(())
}

// ------------------------------------------------------------------ a network card that wakes the PC

#[repr(C)]
#[derive(Default)]
struct Wol {
    cmd: u32,
    can: u32,
    on: u32,
    pass: [u8; 6],
}
#[repr(C)]
struct Request {
    name: [u8; 16],
    data: *mut Wol,
    rest: [u8; 16],
}

fn wake(card: &str, w: &mut Wol) -> Result<(), String> {
    if card.is_empty() || card.len() > 15 {
        return Err("that isn't a network card".into());
    }
    let mut r = Request { name: [0; 16], data: w, rest: [0; 16] };
    r.name[..card.len()].copy_from_slice(card.as_bytes());
    let s = std::net::UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    // SIOCETHTOOL
    if unsafe { libc::ioctl(s.as_raw_fd(), 0x8946, &mut r) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

/// The ways a card can wake the PC, a letter each (g: a magic packet).
fn letters(n: u32) -> String {
    let t: String = "pumbagsf".chars().enumerate().filter(|(i, _)| n >> i & 1 == 1).map(|(_, c)| c).collect();
    if t.is_empty() { "d".into() } else { t }
}

pub fn ethtool(args: &[String]) -> R {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [card] if !card.starts_with('-') => {
            let mut w = Wol { cmd: 5, ..Default::default() };
            println!("Settings for {card}:");
            wake(card, &mut w)?;
            println!("\tSupports Wake-on: {}\n\tWake-on: {}", letters(w.can), letters(w.on));
            Ok(())
        }
        ["-s", card, "wol", how @ ("g" | "d")] => Ok(wake(card, &mut Wol { cmd: 6, on: if how == "g" { 1 << 5 } else { 0 }, ..Default::default() })?),
        _ => Err("ethtool CARD | ethtool -s CARD wol g|d".into()),
    }
}

// ------------------------------------------------------------------ a hard drive's rest

pub fn hdparm(args: &[String]) -> R {
    let [s, n, drive] = args else { return Err("hdparm -S 0..255 DRIVE".into()) };
    let (true, Ok(n)) = (s == "-S", n.parse::<u8>()) else { return Err("hdparm -S 0..255 DRIVE".into()) };
    let f = std::fs::File::open(drive).map_err(|e| format!("{drive}: {e}"))?;
    // HDIO_DRIVE_CMD with "idle" (E3) and the time.
    let mut b = [0xE3u8, n, 0, 0];
    if unsafe { libc::ioctl(f.as_raw_fd(), 0x031f, b.as_mut_ptr()) } < 0 {
        return Err(Bad(5, format!("{drive} didn't take it: {}", std::io::Error::last_os_error())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_slots_one_used() {
        let slot = |size: u16, kind: u8, speed: u16| {
            let mut d = vec![0u8; 0x5C];
            (d[0], d[1]) = (17, 0x5C);
            d[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
            (d[0x10], d[0x12], d[0x17]) = (1, kind, 2);
            d[0x15..0x17].copy_from_slice(&6400u16.to_le_bytes());
            d[0x1C..0x20].copy_from_slice(&(32 * 1024u32).to_le_bytes());
            d[0x20..0x22].copy_from_slice(&speed.to_le_bytes());
            d.extend(b"DIMM_A1\0Kingston\0\0");
            d
        };
        let mut t = vec![0, 4, 0, 0, 0, 0]; // one with no words of its own
        t.extend(slot(0x7FFF, 0x22, 6000));
        t.extend(slot(0, 2, 0));
        t.extend([127, 4, 0, 0, 0, 0]);
        let m = memory(&t);
        let b: Vec<&str> = m.split("\n\n").filter(|b| !b.is_empty()).collect();
        assert_eq!(b.len(), 2, "{m}");
        assert!(b[0].contains("Size: 32 GB") && b[0].contains("Type: DDR5") && b[0].contains("Configured Memory Speed: 6000 MT/s") && b[0].contains("Locator: DIMM_A1") && b[0].contains("Manufacturer: Kingston"));
        assert!(b[1].contains("No Module Installed"));
        for n in 0..t.len() {
            memory(&t[..n]);
        }
    }
    #[test]
    fn the_letters_for_waking() {
        assert_eq!((letters(1 << 5 | 1), letters(0)), ("pg".into(), "d".into()));
        assert!(wake("no-such-card", &mut Wol { cmd: 5, ..Default::default() }).is_err() && wake("", &mut Wol::default()).is_err());
    }
}
