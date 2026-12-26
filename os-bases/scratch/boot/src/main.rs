//! hearth-boot: the boot loader of the from-scratch Hearth base (UEFI, Rust).
//!
//! What can be started is an entry, a folder in `\hearth` on the EFI partition: `a` and `b` (the two system slots,
//! each with its kernel `linux.efi`, its command line `cmdline`, and the processor's microcode `ucode.img` when there
//! is one) and `g1`, `g2`... (a slot with Hearth Store updates on top; its own kernel when an update brought one, else
//! the slot's). `\hearth\state` says which one is the main one, and whether an update is being tried (../state).
//!
//! An update gets one start. hearth-init makes it the main one once Hearth is on the screen; if that doesn't happen,
//! the next start goes back to the one before it by itself. A main one that stops starting (two starts that never
//! got to the screen) goes back to the one before it too. So an update can never leave the computer unable to start.
//!
//! **The start menu** shows only when a key is held while the computer starts (any arrow, Space or Esc; the volume
//! buttons on a handheld), always on the USB stick (for 15 seconds, then the installer), when Settings asked for it, or when a start failed: Hearth, Hearth as it was before the
//! last update, safe graphics, each slot on its own, the other systems on this computer (Windows...), the firmware's
//! own settings, and turning off.
//!
//! Secure Boot isn't supported yet: hearth-boot and the kernel aren't signed with a key firmware knows.

#![no_main]
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write as _;
use core::ffi::c_void;
use core::time::Duration;
use hearth_bootstate::{State, Why, is_entry};
use uefi::boot::{self, LoadImageSource};
use uefi::prelude::*;
use uefi::proto::BootPolicy;
use uefi::proto::console::text::{Color, Key, ScanCode};
use uefi::proto::device_path::DevicePath;
use uefi::proto::device_path::build::{DevicePathBuilder, media::FilePath};
use uefi::proto::loaded_image::LoadedImage;
use uefi::proto::media::file::{Directory, File, FileAttribute, FileInfo, FileMode, RegularFile};
use uefi::proto::media::fs::SimpleFileSystem;
use uefi::runtime::{self, ResetType, VariableAttributes, VariableVendor};
use uefi::{CStr16, CString16, system};

// What's said goes to the PC's screen and serial line. One that doesn't take it (a serial line nobody reads) must never keep the PC from
// starting: uefi's own print! stops hearth-boot, and turns the PC off, when a line can't be written.
struct Said<'a>(&'a mut uefi::proto::console::text::Output);
impl core::fmt::Write for Said<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        // (a piece that didn't go through doesn't take the rest of the line with it)
        let _ = self.0.write_str(s);
        Ok(())
    }
}
macro_rules! print {
    ($($t:tt)*) => {{
        let _ = system::with_stdout(|o| core::fmt::Write::write_fmt(&mut Said(o), format_args!($($t)*)));
    }};
}
macro_rules! println {
    ($($t:tt)*) => { print!("{}\n", format_args!($($t)*)) };
}

// ------------------------------------------------------------------ files on the EFI partition

fn wide(p: &str) -> CString16 {
    CString16::try_from(p).unwrap_or_default()
}

fn open(root: &mut Directory, p: &str, mode: FileMode) -> Option<RegularFile> {
    root.open(&wide(p), mode, FileAttribute::empty()).ok()?.into_regular_file()
}

fn read(root: &mut Directory, p: &str) -> Option<Vec<u8>> {
    let mut f = open(root, p, FileMode::Read)?;
    let size = f.get_boxed_info::<FileInfo>().ok()?.file_size() as usize;
    let mut data = vec![0u8; size];
    let mut at = 0;
    while at < size {
        // some firmware reads at most a few MB at a time
        let end = size.min(at + (1 << 20));
        match f.read(&mut data[at..end]) {
            Ok(0) => break,
            Ok(n) => at += n,
            Err(_) => return None,
        }
    }
    (at == size).then_some(data)
}

fn text(root: &mut Directory, p: &str) -> Option<String> {
    String::from_utf8(read(root, p)?).ok().map(|t| t.trim().to_string())
}

fn there(root: &mut Directory, p: &str) -> bool {
    root.open(&wide(p), FileMode::Read, FileAttribute::empty()).is_ok()
}

fn volume(handle: Handle) -> Option<Directory> {
    boot::open_protocol_exclusive::<SimpleFileSystem>(handle).ok()?.open_volume().ok()
}

// ------------------------------------------------------------------ the state

const STATE: [&str; 2] = ["\\hearth\\state", "\\hearth\\state.bak"];

fn read_state(root: &mut Directory) -> Option<State> {
    let mut one = |p| text_raw(root, p).and_then(|t| State::parse(&t));
    let main = one(STATE[0]);
    State::pick(main, one(STATE[1]))
}

fn text_raw(root: &mut Directory, p: &str) -> Option<String> {
    String::from_utf8(read(root, p)?).ok()
}

/// Both copies written over in place, the backup first (one of the two is always whole).
fn write_state(root: &mut Directory, s: &mut State) {
    let bytes = s.sealed();
    for p in [STATE[1], STATE[0]] {
        let file = open(root, p, FileMode::ReadWrite).or_else(|| open(root, p, FileMode::CreateReadWrite));
        let ok = file.is_some_and(|mut f| f.set_position(0).is_ok() && f.write(&bytes).is_ok() && f.flush().is_ok());
        if !ok {
            println!("[hearth-boot] couldn't write {p}");
        }
    }
}

// ------------------------------------------------------------------ starting an entry

struct Entry {
    name: String,
    kernel: Vec<u8>,
    cmdline: String,
}

/// An entry's kernel and command line, read from the EFI partition.
fn read_entry(root: &mut Directory, name: &str, more: &str) -> Result<Entry, String> {
    let own = |f: &str| format!("\\hearth\\{name}\\{f}");
    let line = text(root, &own("cmdline")).filter(|t| !t.is_empty()).ok_or_else(|| format!("{name} has no command line"))?;
    let slot = if name.len() == 1 { name.to_string() } else {
        let s = line.split_whitespace().find_map(|w| w.strip_prefix("hearth.slot=")).filter(|s| *s == "a" || *s == "b");
        s.ok_or_else(|| format!("{name} doesn't say which slot it's on"))?.to_string()
    };
    // An update without a kernel of its own uses its slot's; the same goes for the microcode.
    let mut place = |f: &str| {
        let p = own(f);
        if there(root, &p) { p } else { format!("\\hearth\\{slot}\\{f}") }
    };
    let (kernel_at, ucode_at) = (place("linux.efi"), place("ucode.img"));
    let kernel = read(root, &kernel_at).filter(|k| k.starts_with(b"MZ")).ok_or_else(|| format!("no kernel for {name}"))?;
    let mut cmdline = line.clone();
    if there(root, &ucode_at) {
        cmdline = format!("initrd={ucode_at} {cmdline}");
    }
    if name.len() == 1 {
        cmdline += &format!(" hearth.slot={slot}");
    }
    cmdline += &format!(" hearth.entry={name}{more}");
    Ok(Entry { name: name.into(), kernel, cmdline })
}

/// The start of EFI_LOADED_IMAGE_PROTOCOL, for the one field the library has no setter for.
#[repr(C)]
struct LoadedImageStart {
    revision: u32,
    parent: *mut c_void,
    system_table: *mut c_void,
    device: *mut c_void,
}

fn start(e: &Entry, esp: Option<Handle>) -> Result<(), String> {
    let name = &e.name;
    let image = boot::load_image(boot::image_handle(), LoadImageSource::FromBuffer { buffer: &e.kernel, file_path: None }).map_err(|x| format!("{name}'s kernel won't load: {x:?}"))?;
    // The kernel's command line (UCS-2, kept alive until the kernel has started).
    let options = CString16::try_from(e.cmdline.as_str()).map_err(|_| "the command line has characters UEFI can't hold".to_string())?;
    {
        let mut li = boot::open_protocol_exclusive::<LoadedImage>(image).map_err(|x| format!("{x:?}"))?;
        unsafe { li.set_load_options(options.as_ptr().cast(), options.num_bytes() as u32) };
        // The kernel reads initrd= (the microcode) from the partition its image says it came from: ours.
        if let (Some(h), Some(raw)) = (esp, li.get_mut()) {
            unsafe { (*(raw as *mut LoadedImage).cast::<LoadedImageStart>()).device = h.as_ptr() };
        }
    }
    println!("[hearth-boot] starting {}: {}", if name.len() == 1 { format!("slot {name}") } else { name.clone() }, e.cmdline);
    boot::start_image(image).map_err(|x| format!("{name}'s kernel stopped: {x:?}"))?;
    drop(options);
    Ok(())
}

// ------------------------------------------------------------------ other systems

#[derive(Clone)]
struct Other {
    name: &'static str,
    file: &'static str,
    volume: Handle,
}

const OTHERS: [(&str, &str); 8] = [
    ("Windows", "\\EFI\\Microsoft\\Boot\\bootmgfw.efi"),
    ("SteamOS", "\\EFI\\steamos\\steamcl.efi"),
    ("Fedora", "\\EFI\\fedora\\shimx64.efi"),
    ("Ubuntu", "\\EFI\\ubuntu\\shimx64.efi"),
    ("Debian", "\\EFI\\debian\\shimx64.efi"),
    ("Linux Mint", "\\EFI\\linuxmint\\shimx64.efi"),
    ("openSUSE", "\\EFI\\opensuse\\shim.efi"),
    ("Another Linux (systemd-boot)", "\\EFI\\systemd\\systemd-bootx64.efi"),
];

fn others() -> Vec<Other> {
    let mut found: Vec<Other> = Vec::new();
    for h in boot::find_handles::<SimpleFileSystem>().unwrap_or_default() {
        let Some(mut root) = volume(h) else { continue };
        for (name, file) in OTHERS {
            if there(&mut root, file) {
                found.push(Other { name, file, volume: h });
            }
        }
    }
    found
}

/// Windows is started the way the firmware itself does it (BootNext and a restart) when the firmware knows it: started
/// from here instead, a BitLocker drive would ask for its recovery key. Otherwise its boot loader is started directly.
fn start_other(o: &Other) -> Result<(), String> {
    if o.name == "Windows" {
        if let Some(n) = firmware_entry("bootmgfw.efi") {
            let attrs = VariableAttributes::NON_VOLATILE | VariableAttributes::BOOTSERVICE_ACCESS | VariableAttributes::RUNTIME_ACCESS;
            if runtime::set_variable(cstr16!("BootNext"), &VariableVendor::GLOBAL_VARIABLE, attrs, &n.to_le_bytes()).is_ok() {
                runtime::reset(ResetType::COLD, Status::SUCCESS, None);
            }
        }
    }
    let mut bytes = Vec::new();
    let file = wide(o.file);
    let image = {
        let dp = boot::open_protocol_exclusive::<DevicePath>(o.volume).map_err(|e| format!("{e:?}"))?;
        let mut b = DevicePathBuilder::with_vec(&mut bytes);
        for node in dp.node_iter() {
            b = b.push(&node).map_err(|e| format!("{e:?}"))?;
        }
        let whole = b.push(&FilePath { path_name: &file }).and_then(|b| b.finalize()).map_err(|e| format!("{e:?}"))?;
        boot::load_image(boot::image_handle(), LoadImageSource::FromDevicePath { device_path: whole, boot_policy: BootPolicy::ExactMatch }).map_err(|e| format!("{} won't load: {e:?}", o.name))?
    };
    boot::start_image(image).map_err(|e| format!("{} stopped: {e:?}", o.name))
}

/// The number of the firmware's own boot entry whose file has this name.
fn firmware_entry(file: &str) -> Option<u16> {
    let want: Vec<u8> = file.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let (order, _) = runtime::get_variable_boxed(cstr16!("BootOrder"), &VariableVendor::GLOBAL_VARIABLE).ok()?;
    for n in order.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])) {
        let Ok((data, _)) = runtime::get_variable_boxed(&wide(&format!("Boot{n:04X}")), &VariableVendor::GLOBAL_VARIABLE) else { continue };
        let lower: Vec<u8> = data.iter().map(|b| b.to_ascii_lowercase()).collect();
        if lower.windows(want.len()).any(|w| w == want) {
            return Some(n);
        }
    }
    None
}

/// Restarts into the firmware's own settings, when it can do that.
fn firmware_settings() {
    let vendor = VariableVendor::GLOBAL_VARIABLE;
    let number = |name: &CStr16| runtime::get_variable_boxed(name, &vendor).ok().and_then(|(d, _)| Some(u64::from_le_bytes(d.get(..8)?.try_into().ok()?)));
    let attrs = VariableAttributes::NON_VOLATILE | VariableAttributes::BOOTSERVICE_ACCESS | VariableAttributes::RUNTIME_ACCESS;
    let now = number(cstr16!("OsIndications")).unwrap_or(0);
    if runtime::set_variable(cstr16!("OsIndications"), &vendor, attrs, &(now | 1).to_le_bytes()).is_ok() {
        runtime::reset(ResetType::COLD, Status::SUCCESS, None);
    }
    println!("This computer's firmware can't be told to open its settings: restart and press its own key (often F2 or Del).");
    boot::stall(Duration::from_secs(5));
}

fn can_open_settings() -> bool {
    runtime::get_variable_boxed(cstr16!("OsIndicationsSupported"), &VariableVendor::GLOBAL_VARIABLE).is_ok_and(|(d, _)| d.first().is_some_and(|b| b & 1 != 0))
}

// ------------------------------------------------------------------ the start menu

#[derive(Clone)]
enum Act {
    /// An entry, and what's added to its command line.
    Start(String, &'static str),
    Other(Other),
    Settings,
    Off,
}

fn key() -> Option<Key> {
    system::with_stdin(|i| i.read_key()).ok().flatten()
}

fn asks_for_menu(k: &Key) -> bool {
    match k {
        Key::Special(s) => *s != ScanCode::NULL,
        Key::Printable(c) => char::from(*c) == ' ',
    }
}

/// Whether a key is held while the computer starts: looked for during a moment (a held key repeats).
fn key_held() -> bool {
    for _ in 0..16 {
        while let Some(k) = key() {
            if asks_for_menu(&k) {
                return true;
            }
        }
        boot::stall(Duration::from_millis(25));
    }
    false
}

const SAFE: &str = " nomodeset hearth.safe=1";

fn choices(root: &mut Directory, s: &State, installer: bool) -> Vec<(String, Act)> {
    let mut v: Vec<(String, Act)> = Vec::new();
    if installer {
        v.push(("Install Hearth OS".into(), Act::Start(s.good.clone(), INSTALLER)));
        v.push(("Try Hearth OS from this USB stick (nothing is installed)".into(), Act::Start(s.good.clone(), "")));
        v.push(("Try it with safe graphics (if the screen stays black)".into(), Act::Start(s.good.clone(), SAFE)));
        v.push(("Install with safe graphics (if the screen stays black)".into(), Act::Start(s.good.clone(), " hearth.installer=1 nomodeset hearth.safe=1")));
    } else {
        v.push(("Hearth OS".into(), Act::Start(s.good.clone(), "")));
        if let Some(b) = s.before.clone().filter(|b| *b != s.good) {
            v.push(("Hearth OS as it was before the last update".into(), Act::Start(b, "")));
        }
        v.push(("Hearth OS with safe graphics (if the screen stays black)".into(), Act::Start(s.good.clone(), SAFE)));
        for slot in ["a", "b"] {
            if s.good != slot && s.before.as_deref() != Some(slot) && there(root, &format!("\\hearth\\{slot}\\linux.efi")) {
                v.push((format!("Hearth OS, system {slot} without Store updates"), Act::Start(slot.into(), "")));
            }
        }
    }
    for o in others() {
        v.push((o.name.to_string(), Act::Other(o)));
    }
    if can_open_settings() {
        v.push(("This computer's firmware (BIOS) settings".into(), Act::Settings));
    }
    v.push(("Turn off".into(), Act::Off));
    v
}

/// Shows the menu until something is picked; after `seconds` (0: never) without a key, the first one.
fn menu(items: &[(String, Act)], why: &str, seconds: u32) -> usize {
    let mut at = 0usize;
    let mut left = seconds * 20;
    let mut drawn = (usize::MAX, u32::MAX);
    loop {
        let secs = left.div_ceil(20);
        if drawn != (at, secs) {
            if drawn.0 == usize::MAX {
                system::with_stdout(|o| {
                    let _ = o.set_color(Color::LightGray, Color::Black);
                    let _ = o.clear();
                });
                println!("\n  Hearth OS: what should start?\n");
                if !why.is_empty() {
                    println!("  {why}\n");
                }
            }
            let top = if why.is_empty() { 3 } else { 5 };
            for (i, (name, _)) in items.iter().enumerate() {
                system::with_stdout(|o| {
                    let _ = o.set_cursor_position(0, top + i);
                    let _ = if i == at { o.set_color(Color::Black, Color::Brown) } else { o.set_color(Color::LightGray, Color::Black) };
                });
                print!("  {} {name}  ", if i == at { '>' } else { ' ' });
            }
            system::with_stdout(|o| {
                let _ = o.set_color(Color::LightGray, Color::Black);
                let _ = o.set_cursor_position(0, top + items.len() + 1);
            });
            if seconds > 0 && left > 0 {
                print!("  Up and Down to choose, Enter to start. Starting by itself in {secs} s.  ");
            } else {
                print!("  Up and Down to choose, Enter to start.                                ");
            }
            drawn = (at, secs);
        }
        while let Some(k) = key() {
            match k {
                Key::Special(ScanCode::UP) => {
                    at = (at + items.len() - 1) % items.len();
                    left = 0;
                }
                Key::Special(ScanCode::DOWN) => {
                    at = (at + 1) % items.len();
                    left = 0;
                }
                Key::Printable(c) if char::from(c) == '\r' || char::from(c) == '\n' => {
                    println!("\n");
                    return at;
                }
                // the key that opened the menu, still held
                _ => {}
            }
        }
        boot::stall(Duration::from_millis(50));
        if seconds > 0 && left > 0 {
            left -= 1;
            if left == 0 {
                println!("\n");
                return at;
            }
        }
    }
}

const INSTALLER: &str = " hearth.installer=1";

#[entry]
fn main() -> Status {
    if uefi::helpers::init().is_err() {
        return Status::ABORTED;
    }
    // Firmware restarts a computer whose boot loader takes 5 minutes; the menu may wait longer than that.
    let _ = boot::set_watchdog_timer(0, 0x1_0000, None);
    println!("[hearth-boot] Hearth's boot loader");
    let esp = boot::open_protocol_exclusive::<LoadedImage>(boot::image_handle()).ok().and_then(|li| li.device());
    let Some(mut root) = esp.and_then(volume) else {
        println!("[hearth-boot] can't read the EFI partition");
        boot::stall(Duration::from_secs(10));
        return Status::NOT_FOUND;
    };
    let mut state = read_state(&mut root).unwrap_or_else(|| {
        println!("[hearth-boot] no state found: starting slot a");
        State::new("a")
    });
    // The installer's USB stick: its first choice is installing.
    let installer = there(&mut root, "\\hearth\\installer");
    let asked = state.menu;
    let (mut pick, why) = state.choose();
    let mut more = if installer { INSTALLER } else { "" };
    let mut told = String::new();
    match &why {
        Why::Main => {}
        Why::Try(left) => println!("[hearth-boot] trying the update in {} ({left} tries left after this one)", words(&pick)),
        Why::FellBack(t) => {
            println!("[hearth-boot] the update in {} didn't start: back to {}", words(t), words(&pick));
            told = "The last update didn't start, so Hearth OS goes back to the one before it.".into();
        }
        Why::OneBefore(bad) => {
            println!("[hearth-boot] {} didn't start twice: back to {}", words(bad), words(&pick));
            told = "Hearth OS didn't start twice, so it goes back to the one before the last update.".into();
        }
        Why::KeepsFailing => {
            println!("[hearth-boot] {} didn't get to the screen the last times", words(&pick));
            told = "Hearth OS didn't get to the screen the last times. Safe graphics may help.".into();
        }
    }
    // A slot whose kernel isn't even there counts as a failed update straight away.
    if let Why::Try(_) = why {
        if let Err(e) = read_entry(&mut root, &pick, "") {
            println!("[hearth-boot] {e}: the update can't be tried");
            state.failed = state.trying.take();
            pick = state.good.clone();
        }
    }
    write_state(&mut root, &mut state);
    let held = key_held();
    // The USB stick always asks: installing isn't the only thing it's for.
    if held || asked || installer || !told.is_empty() {
        let mut why = told.clone();
        loop {
            let items = choices(&mut root, &state, installer);
            // After a failed start it goes on by itself; opened by hand, it waits.
            let n = menu(&items, &why, if held || asked { 0 } else if installer { 15 } else { 5 });
            println!("[hearth-boot] picked: {}", items[n].0);
            match items[n].1.clone() {
                Act::Start(e, m) => {
                    // An update waiting for its try keeps it: something else was picked now.
                    if e != pick && matches!(state.trying.as_deref(), Some(t) if t == pick) {
                        state.tries += 1;
                        write_state(&mut root, &mut state);
                    }
                    pick = e;
                    more = m;
                    break;
                }
                Act::Other(o) => {
                    if let Err(e) = start_other(&o) {
                        why = e;
                    }
                }
                Act::Settings => firmware_settings(),
                Act::Off => runtime::reset(ResetType::SHUTDOWN, Status::SUCCESS, None),
            }
        }
    }
    // The one picked, then every other one there is: the computer starts as long as anything on it can.
    let mut order = vec![pick.clone()];
    order.extend([Some(state.good.clone()), state.before.clone(), Some("a".into()), Some("b".into())].into_iter().flatten());
    let mut done: Vec<String> = Vec::new();
    for name in order {
        if done.contains(&name) || !is_entry(&name) {
            continue;
        }
        // Every start from the stick says so: hearth-init then locks this PC's own drives, or doesn't start (init/src/keep.rs).
        match read_entry(&mut root, &name, &format!("{more}{}", if installer { " hearth.stick=1" } else { "" })) {
            Ok(e) => {
                if let Err(x) = start(&e, esp) {
                    println!("[hearth-boot] {x}");
                }
            }
            Err(x) => println!("[hearth-boot] {x}"),
        }
        done.push(name);
    }
    println!("[hearth-boot] nothing on this disk can start. Start from the Hearth USB stick to put Hearth back (your files are kept on the disk).");
    boot::stall(Duration::from_secs(30));
    Status::LOAD_ERROR
}

fn words(entry: &str) -> String {
    if entry.len() == 1 { format!("slot {entry}") } else { entry.into() }
}
