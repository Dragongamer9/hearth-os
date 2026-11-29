//! hearth-inputcheck: proves the C groundwork works inside Hearth from scratch. libinput (with libevdev, mtdev and
//! libudev-zero) finds the keyboard and mouse; xkbcommon turns a key into a letter with the US layout from
//! xkeyboard-config. Prints INPUT-OK when both work.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::OwnedFd;
use std::path::Path;

use input::{Libinput, LibinputInterface};

struct Open;

impl LibinputInterface for Open {
    fn open_restricted(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32> {
        OpenOptions::new()
            .custom_flags(flags)
            .read(true)
            .write((flags & libc::O_ACCMODE == libc::O_WRONLY) | (flags & libc::O_ACCMODE == libc::O_RDWR))
            .open(path)
            .map(|f: File| f.into())
            .map_err(|e| e.raw_os_error().unwrap_or(libc::EIO))
    }
    fn close_restricted(&mut self, fd: OwnedFd) {
        drop(File::from(fd));
    }
}

fn main() {
    let mut ok = true;
    // libinput: every input device the kernel made.
    let mut li = Libinput::new_from_path(Open);
    let mut found = 0;
    let mut entries: Vec<_> = std::fs::read_dir("/dev/input").into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event"))).collect();
    entries.sort();
    for p in entries {
        if let Some(dev) = li.path_add_device(&p.to_string_lossy()) {
            let mut kinds = Vec::new();
            for (cap, name) in [(input::DeviceCapability::Keyboard, "keyboard"), (input::DeviceCapability::Pointer, "pointer"), (input::DeviceCapability::Touch, "touch"), (input::DeviceCapability::Gesture, "gestures")] {
                if dev.has_capability(cap) {
                    kinds.push(name);
                }
            }
            println!("[hearth-inputcheck] {}: {} ({})", p.display(), dev.name(), kinds.join(", "));
            found += 1;
        }
    }
    if found == 0 {
        println!("[hearth-inputcheck] libinput found no input devices");
        ok = false;
    }
    let _ = li.dispatch();
    // xkbcommon: the US layout, and the key that types "a" (evdev 30 + 8).
    let ctx = xkbcommon::xkb::Context::new(xkbcommon::xkb::CONTEXT_NO_FLAGS);
    match xkbcommon::xkb::Keymap::new_from_names(&ctx, "evdev", "pc105", "us", "", None, xkbcommon::xkb::KEYMAP_COMPILE_NO_FLAGS) {
        Some(km) => {
            let state = xkbcommon::xkb::State::new(&km);
            let a = state.key_get_utf8(xkbcommon::xkb::Keycode::new(30 + 8));
            println!("[hearth-inputcheck] xkbcommon, US layout: the A key types {a:?}");
            ok &= a == "a";
        }
        None => {
            println!("[hearth-inputcheck] xkbcommon couldn't make the US layout (is /usr/share/X11/xkb there?)");
            ok = false;
        }
    }
    println!("[hearth-inputcheck] {}", if ok { "INPUT-OK" } else { "INPUT-FAILED" });
    std::process::exit(if ok { 0 } else { 1 });
}
