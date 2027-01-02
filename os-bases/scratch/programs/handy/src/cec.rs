//! `cec-ctl --playback --to 0 --standby | --image-view-on`: the TV off and on over HDMI (the kernel's CEC devices). Tells every TV
//! the PC has such a line to; ends with 1 when no TV heard it.

use crate::{names, R};
use std::os::fd::AsRawFd;

#[repr(C)]
#[derive(Clone, Copy)]
struct Msg {
    tx_ts: u64,
    rx_ts: u64,
    len: u32,
    timeout: u32,
    sequence: u32,
    flags: u32,
    msg: [u8; 16],
    reply: u8,
    rx_status: u8,
    tx_status: u8,
    tx_arb_lost: u8,
    tx_nack: u8,
    tx_low_drive: u8,
    tx_error: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LogAddrs {
    log_addr: [u8; 4],
    log_addr_mask: u16,
    cec_version: u8,
    num_log_addrs: u8,
    vendor_id: u32,
    flags: u32,
    osd_name: [u8; 15],
    primary_device_type: [u8; 4],
    log_addr_type: [u8; 4],
    all_device_types: [u8; 4],
    features: [[u8; 12]; 4],
}

/// _IOWR('a', nr, size) and _IOR.
const fn code(write: bool, nr: u32, size: usize) -> u32 {
    (if write { 3 } else { 2 }) << 30 | (size as u32) << 16 | (b'a' as u32) << 8 | nr
}
const G_LOG_ADDRS: u32 = code(false, 3, std::mem::size_of::<LogAddrs>());
const S_LOG_ADDRS: u32 = code(true, 4, std::mem::size_of::<LogAddrs>());
const TRANSMIT: u32 = code(true, 5, std::mem::size_of::<Msg>());

fn ask<T>(f: &std::fs::File, what: u32, v: &mut T) -> Result<(), String> {
    if unsafe { libc::ioctl(f.as_raw_fd(), what as _, v as *mut T) } < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

fn tell(dev: &str, word: u8) -> Result<(), String> {
    let f = std::fs::File::options().read(true).write(true).open(dev).map_err(|e| e.to_string())?;
    let mut a: LogAddrs = unsafe { std::mem::zeroed() };
    ask(&f, G_LOG_ADDRS, &mut a)?;
    if a.log_addr_mask == 0 {
        // Who we are on the line: a player, as a console is.
        a = unsafe { std::mem::zeroed() };
        (a.cec_version, a.num_log_addrs, a.vendor_id) = (5, 1, 0xFFFF_FFFF);
        a.osd_name[..9].copy_from_slice(b"Brackhorn");
        (a.primary_device_type[0], a.log_addr_type[0], a.all_device_types[0]) = (4, 3, 0x10);
        ask(&f, S_LOG_ADDRS, &mut a)?;
        ask(&f, G_LOG_ADDRS, &mut a)?;
    }
    let from = a.log_addr[0];
    if from > 14 {
        return Err("no place on the line".into());
    }
    let mut m: Msg = unsafe { std::mem::zeroed() };
    m.len = 2;
    m.msg[..2].copy_from_slice(&[from << 4, word]); // to 0: the TV
    ask(&f, TRANSMIT, &mut m)?;
    if m.tx_status & 1 == 0 {
        return Err("the TV didn't hear it (HDMI-CEC may be off in its menu)".into());
    }
    Ok(())
}

pub fn command(args: &[String]) -> R {
    let has = |w: &str| args.iter().any(|a| a == w);
    let word = if has("--standby") { 0x36 } else if has("--image-view-on") { 0x04 } else { return Err("cec-ctl --playback --to 0 --standby | --image-view-on".into()) };
    let (mut heard, mut why) = (false, "this PC has no HDMI-CEC".to_string());
    for n in names("/dev").iter().filter(|n| n.strip_prefix("cec").is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))) {
        match tell(&format!("/dev/{n}"), word) {
            Ok(()) => heard = true,
            Err(e) => why = format!("{n}: {e}"),
        }
    }
    if heard { Ok(()) } else { Err(why.into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_the_kernel_has_them() {
        // linux/cec.h: CEC_TRANSMIT 0xc0386105, CEC_ADAP_G_LOG_ADDRS 0x805c6103, CEC_ADAP_S_LOG_ADDRS 0xc05c6104
        assert_eq!((std::mem::size_of::<Msg>(), std::mem::size_of::<LogAddrs>()), (56, 92));
        assert_eq!((TRANSMIT, G_LOG_ADDRS, S_LOG_ADDRS), (0xc038_6105, 0x805c_6103, 0xc05c_6104));
    }
}
