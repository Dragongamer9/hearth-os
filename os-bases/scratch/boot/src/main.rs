//! hearth-boot: the boot loader of the from-scratch Hearth base (UEFI, Rust).
//!
//! The disk has two system slots, a and b, each with its kernel (`\hearth\<slot>\linux.efi`) and command line
//! (`\hearth\<slot>\cmdline`) on the EFI partition and its system on its own partition. `\hearth\state` says which
//! slot is good and whether an update is being tried:
//!
//! ```text
//! good=a
//! trying=b
//! tries=1
//! ```
//!
//! An update gets `tries` starts. hearth-init marks the slot good once it has started properly; if the tries run out
//! first, the next start goes back to the good slot and says the update failed (`failed=b`). So an update can never
//! leave the computer unable to start. The state is written twice (`state.bak` first), so a power cut while writing
//! can't lose it.

#![no_main]
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use uefi::boot::{self, LoadImageSource};
use uefi::fs::{FileSystem, PathBuf};
use uefi::prelude::*;
use uefi::proto::loaded_image::LoadedImage;
use uefi::{CString16, println};

#[derive(Clone, Debug, PartialEq)]
struct State {
    good: String,
    trying: Option<String>,
    tries: u32,
    failed: Option<String>,
}

fn path(p: &str) -> PathBuf {
    PathBuf::from(CString16::try_from(p).unwrap_or_default())
}

impl State {
    fn parse(text: &str) -> Option<State> {
        let mut s = State { good: String::new(), trying: None, tries: 0, failed: None };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "good" if v == "a" || v == "b" => s.good = v.to_string(),
                "trying" if v == "a" || v == "b" => s.trying = Some(v.to_string()),
                "tries" => s.tries = v.parse().unwrap_or(0),
                "failed" if v == "a" || v == "b" => s.failed = Some(v.to_string()),
                _ => {}
            }
        }
        (!s.good.is_empty()).then_some(s)
    }

    fn text(&self) -> String {
        let mut t = format!("good={}\n", self.good);
        if let Some(x) = &self.trying {
            t += &format!("trying={x}\ntries={}\n", self.tries);
        }
        if let Some(x) = &self.failed {
            t += &format!("failed={x}\n");
        }
        t
    }

    fn read(fs: &mut FileSystem) -> State {
        for f in ["\\hearth\\state", "\\hearth\\state.bak"] {
            if let Some(s) = fs.read(path(f)).ok().and_then(|b| String::from_utf8(b).ok()).and_then(|t| State::parse(&t)) {
                return s;
            }
        }
        println!("[hearth-boot] no state found: starting slot a");
        State { good: "a".into(), trying: None, tries: 0, failed: None }
    }

    fn write(&self, fs: &mut FileSystem) {
        let t = self.text();
        // The backup first: one of the two is always whole.
        for f in ["\\hearth\\state.bak", "\\hearth\\state"] {
            if let Err(e) = fs.write(path(f), t.as_bytes()) {
                println!("[hearth-boot] couldn't write {f}: {e:?}");
            }
        }
    }

    /// Which slot to start now (and what changes because of it).
    fn choose(&mut self) -> String {
        if let Some(t) = self.trying.clone() {
            if self.tries > 0 {
                self.tries -= 1;
                println!("[hearth-boot] trying the update in slot {t} ({} tries left after this one)", self.tries);
                return t;
            }
            println!("[hearth-boot] the update in slot {t} didn't start: back to slot {}", self.good);
            self.failed = Some(t);
            self.trying = None;
        }
        self.good.clone()
    }
}

/// A slot's kernel and command line, read from the EFI partition.
fn read_slot(fs: &mut FileSystem, slot: &str) -> Result<(Vec<u8>, String), String> {
    let kernel = fs.read(path(&format!("\\hearth\\{slot}\\linux.efi"))).map_err(|e| format!("no kernel in slot {slot}: {e:?}"))?;
    let cmdline = fs.read(path(&format!("\\hearth\\{slot}\\cmdline"))).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    Ok((kernel, format!("{} hearth.slot={slot}", cmdline.trim())))
}

fn start(slot: &str, kernel: &[u8], cmdline: &str) -> Result<(), String> {
    let image = boot::load_image(boot::image_handle(), LoadImageSource::FromBuffer { buffer: kernel, file_path: None }).map_err(|e| format!("slot {slot}'s kernel won't load: {e:?}"))?;
    // The kernel's command line (UCS-2, kept alive until the kernel has started).
    let options = CString16::try_from(cmdline).map_err(|_| "the command line has characters UEFI can't hold".to_string())?;
    {
        let mut li = boot::open_protocol_exclusive::<LoadedImage>(image).map_err(|e| format!("{e:?}"))?;
        unsafe { li.set_load_options(options.as_ptr().cast(), options.num_bytes() as u32) };
    }
    println!("[hearth-boot] starting slot {slot}: {cmdline}");
    boot::start_image(image).map_err(|e| format!("slot {slot}'s kernel stopped: {e:?}"))?;
    drop(options);
    Ok(())
}

#[entry]
fn main() -> Status {
    if uefi::helpers::init().is_err() {
        return Status::ABORTED;
    }
    println!("[hearth-boot] Hearth's boot loader");
    let Ok(sfs) = boot::get_image_file_system(boot::image_handle()) else {
        println!("[hearth-boot] can't read the EFI partition");
        return Status::NOT_FOUND;
    };
    let mut fs = FileSystem::new(sfs);
    let mut state = State::read(&mut fs);
    let before = state.clone();
    let slot = state.choose();
    let other = if slot == "a" { "b" } else { "a" };
    let chosen = read_slot(&mut fs, &slot);
    let fallback = read_slot(&mut fs, other);
    // A slot whose kernel isn't even there counts as a failed update straight away.
    if chosen.is_err() && state.trying.as_deref() == Some(slot.as_str()) {
        state.trying = None;
        state.failed = Some(slot.clone());
    }
    if state != before {
        state.write(&mut fs);
    }
    // Let go of the EFI partition before the kernel starts.
    drop(fs);
    match chosen {
        Ok((k, c)) => {
            if let Err(e) = start(&slot, &k, &c) {
                println!("[hearth-boot] {e}");
            }
        }
        Err(e) => println!("[hearth-boot] {e}"),
    }
    // Only reached if the chosen slot didn't start at all: the other one, so the computer still starts.
    match fallback {
        Ok((k, c)) => {
            if let Err(e) = start(other, &k, &c) {
                println!("[hearth-boot] {e}: nothing to start");
            }
        }
        Err(e) => println!("[hearth-boot] {e}: nothing to start"),
    }
    boot::stall(core::time::Duration::from_secs(10));
    Status::LOAD_ERROR
}
