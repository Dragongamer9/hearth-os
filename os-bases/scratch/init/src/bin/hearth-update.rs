//! hearth-update: puts a new Hearth system into the slot that isn't running and asks hearth-boot to try it once at
//! the next start. If it starts, hearth-init makes it the main one; if it doesn't, the next start goes back to the
//! slot running now, by itself. Nothing is changed in the running slot, and a restart is never done by itself.
//!
//!   hearth-update status
//!   hearth-update apply SYSTEM.sqfs KERNEL.efi

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use hearth_init::slots;

const ESP: &str = "/boot/efi/hearth";

fn current_slot() -> Option<String> {
    std::fs::read_to_string("/proc/cmdline").ok()?.split_whitespace().find_map(|w| w.strip_prefix("hearth.slot=")).map(str::to_string)
}

fn other(slot: &str) -> &'static str {
    if slot == "a" { "b" } else { "a" }
}

/// Copies the system image onto the slot's partition, then reads it back to be sure every byte is right.
fn write_system(image: &Path, dev: &str) -> Result<u64, String> {
    let size = std::fs::metadata(image).map_err(|e| format!("can't read {}: {e}", image.display()))?.len();
    let name = dev.trim_start_matches("/dev/");
    let room = std::fs::read_to_string(format!("/sys/class/block/{name}/size")).ok().and_then(|s| s.trim().parse::<u64>().ok()).map(|s| s * 512).ok_or("can't tell how big the slot is")?;
    if size > room {
        return Err(format!("the new system is {} MB but the slot holds {} MB", size >> 20, room >> 20));
    }
    let mut src = std::fs::File::open(image).map_err(|e| e.to_string())?;
    let mut dst = std::fs::OpenOptions::new().write(true).read(true).open(dev).map_err(|e| format!("can't open {dev}: {e}"))?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = src.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n]).map_err(|e| format!("writing {dev}: {e}"))?;
    }
    dst.sync_all().map_err(|e| e.to_string())?;
    // Read back and compare.
    src.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    dst.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut back = vec![0u8; 1 << 20];
    let mut left = size;
    while left > 0 {
        let want = left.min(buf.len() as u64) as usize;
        src.read_exact(&mut buf[..want]).map_err(|e| e.to_string())?;
        dst.read_exact(&mut back[..want]).map_err(|e| e.to_string())?;
        if buf[..want] != back[..want] {
            return Err(format!("{dev} doesn't hold what was written (a bad disk?): nothing was changed for the next start"));
        }
        left -= want as u64;
    }
    Ok(size)
}

fn apply(system: &Path, kernel: &Path) -> Result<(), String> {
    let now = current_slot().ok_or("this Hearth didn't start from a slot (no hearth.slot): nothing to update")?;
    let next = other(&now);
    let dir = Path::new(ESP);
    let mut state = slots::read(dir).ok_or("the slot state on the EFI partition can't be read: nothing was changed")?;
    if state.good != now {
        return Err(format!("slot {now} is running but slot {} is the main one: start the main one first", state.good));
    }
    if !dir.join(next).join("cmdline").exists() {
        return Err(format!("slot {next} has no command line on the EFI partition: this disk wasn't made with two slots"));
    }
    let dev = slots::partition_named(&format!("HEARTH-SYSTEM-{}", next.to_uppercase())).ok_or(format!("can't find slot {next}'s partition"))?;
    println!("[hearth-update] running slot {now}; putting the new system into slot {next} ({dev})");
    // The old try (if any) is off while slot b is being written: a half-written slot is never tried.
    if state.trying.is_some() {
        state.trying = None;
        state.tries = 0;
        slots::write(dir, &state).map_err(|e| e.to_string())?;
    }
    let size = write_system(system, &dev)?;
    println!("[hearth-update] wrote and checked {} MB", size >> 20);
    let k = dir.join(next).join("linux.efi");
    let tmp = dir.join(next).join("linux.new");
    std::fs::copy(kernel, &tmp).map_err(|e| format!("can't copy the kernel: {e}"))?;
    std::fs::rename(&tmp, &k).map_err(|e| format!("can't put the kernel in place: {e}"))?;
    state.trying = Some(next.to_string());
    state.tries = 1;
    state.failed = None;
    slots::write(dir, &state).map_err(|e| e.to_string())?;
    println!("[hearth-update] ready: restart to try it. If it doesn't start, Hearth goes back to slot {now} by itself.");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["status"] => {
            let now = current_slot().unwrap_or_else(|| "none (a start-up image)".into());
            match slots::read(Path::new(ESP)) {
                Some(s) => {
                    println!("running slot {now}; {}", s.text().replace('\n', " ").trim());
                    Ok(())
                }
                None => Err("the slot state can't be read".to_string()),
            }
        }
        ["apply", system, kernel] => apply(Path::new(system), Path::new(kernel)),
        _ => Err("hearth-update status | apply SYSTEM.sqfs KERNEL.efi".into()),
    };
    if let Err(e) = r {
        eprintln!("[hearth-update] {e}");
        std::process::exit(1);
    }
}
