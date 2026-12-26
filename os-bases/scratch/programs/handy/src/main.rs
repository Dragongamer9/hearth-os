//! hearth-handy: the small programs Settings, Files, Capture and the Task Manager start, in one file for Hearth from scratch. Each
//! answers to the name its helper on Hearth OS (Debian) calls, with the words that helper reads, and only what is used of it:
//!
//!   ddcutil        a screen's own brightness and standby, over its cable (ddc.rs)
//!   cec-ctl        the TV on and off over HDMI (cec.rs)
//!   boltctl        Thunderbolt and USB4 devices: allow, remember, forget (bolt.rs)
//!   usbguard       USB devices: allowed or kept blocked (usb.rs)
//!   lsusb          what's plugged in, by name (usb.rs)
//!   scanimage      scanners that need no driver, on the network or a cable (scan.rs)
//!   usb-printers   printers and scanners on a USB cable, for CUPS and scanimage (usbprint.rs; root, only while one is plugged in)
//!   zbarimg        QR codes in a picture (qr.rs)
//!   heif-dec       an iPhone's picture (HEIC) as PNG or JPEG, with FFmpeg (heif.rs)
//!   hunspell       spelling, with Hunspell's dictionaries (spell.rs)
//!   wrestool, icotool   a Windows program's own icon (icons.rs)
//!   gcore          a program's memory in a file, for looking into a crash (dump.rs)
//!   mokutil        whether Secure Boot is on (below)
//!   dmidecode, ethtool, hdparm   the memory slots, waking over the network, a hard drive's rest (small.rs)
//!   orca           the screen reader (reader.rs)
//!
//! Nothing of it runs unless something asks. What needs root (allowing a device) is asked of hearth-sys, which asks polkit.

mod bolt;
mod cec;
mod ddc;
mod dump;
mod heif;
mod icons;
#[allow(dead_code)]
#[path = "../../../services/hearth-sys/src/mdns.rs"]
mod mdns;
mod qr;
mod reader;
mod scan;
mod small;
mod spell;
mod usb;
mod usbprint;

/// What went wrong, in words, and the number to end with.
pub struct Bad(pub i32, pub String);
impl From<String> for Bad {
    fn from(s: String) -> Bad {
        Bad(1, s)
    }
}
impl From<&str> for Bad {
    fn from(s: &str) -> Bad {
        Bad(1, s.into())
    }
}
pub type R<T = ()> = Result<T, Bad>;

pub fn read(path: impl AsRef<std::path::Path>) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

/// The names of what's in a folder, in order.
pub fn names(dir: impl AsRef<std::path::Path>) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    v.sort();
    v
}

/// The word after `--name` (or `--name=word`).
pub fn option(args: &[String], names: &[&str]) -> Option<String> {
    args.iter().enumerate().find_map(|(i, a)| {
        if names.contains(&a.as_str()) {
            return args.get(i + 1).cloned();
        }
        let (k, v) = a.split_once('=')?;
        names.contains(&k).then(|| v.to_string())
    })
}

/// Asks hearth-sys (root) to do something to a device; it asks polkit whether this person may.
pub fn ask_system(method: &str, device: &str, how: &str) -> R {
    let c = zbus::blocking::Connection::system().map_err(|e| format!("the system's message bus didn't answer: {e}"))?;
    c.call_method(Some("fun.hearth.System1"), "/fun/hearth/System1", Some("fun.hearth.System1"), method, &(device, how)).map(|_| ()).map_err(|e| match e {
        zbus::Error::MethodError(_, Some(m), _) => Bad(1, m),
        e => Bad(1, e.to_string()),
    })
}

/// `mokutil --sb-state`, from the firmware's own word (four bytes of kind first, then 1 or 0).
fn secure_boot(vars: &str) -> R {
    let v = std::fs::read(format!("{vars}/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"));
    match v {
        Ok(b) if b.len() >= 5 => {
            println!("SecureBoot {}", if b[4] == 1 { "enabled" } else { "disabled" });
            Ok(())
        }
        _ if std::path::Path::new("/sys/firmware/efi").exists() => Err("This system doesn't support Secure Boot".into()),
        _ => Err("EFI variables are not supported on this system".into()),
    }
}

fn main() {
    if std::env::var_os("DBUS_SYSTEM_BUS_ADDRESS").is_none() {
        std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/run/dbus/system_bus_socket");
    }
    // (a list cut short by `head` isn't a crash)
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let args: Vec<String> = std::env::args().collect();
    let name = args.first().and_then(|a| a.rsplit('/').next()).unwrap_or("").to_string();
    let (name, rest) = if name.starts_with("hearth-handy") { (args.get(1).cloned().unwrap_or_default(), args.get(2..).unwrap_or(&[]).to_vec()) } else { (name, args[1..].to_vec()) };
    let r = match name.as_str() {
        "ddcutil" => ddc::command(&rest),
        "cec-ctl" => cec::command(&rest),
        "boltctl" => bolt::command(&rest),
        "usbguard" => usb::guard(&rest),
        "lsusb" => usb::list(&rest),
        "scanimage" => scan::command(&rest),
        "usb-printers" => usbprint::serve(),
        "zbarimg" => qr::command(&rest),
        "heif-dec" | "heif-convert" => heif::main(&rest),
        "hunspell" => spell::command(&rest),
        "wrestool" => icons::wrestool(&rest),
        "icotool" => icons::icotool(&rest),
        "gcore" => dump::command(&rest),
        "mokutil" => secure_boot("/sys/firmware/efi/efivars"),
        "dmidecode" => small::dmidecode(&rest),
        "ethtool" => small::ethtool(&rest),
        "hdparm" => small::hdparm(&rest),
        "orca" => reader::command(&rest),
        _ => Err("usage: hearth-handy ddcutil | cec-ctl | boltctl | usbguard | lsusb | scanimage | usb-printers | zbarimg | hunspell | wrestool | icotool | gcore | mokutil | dmidecode | ethtool | hdparm | orca ...".into()),
    };
    if let Err(Bad(code, why)) = r {
        if !why.is_empty() {
            eprintln!("{why}");
        }
        std::process::exit(code);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn options_both_ways() {
        let a: Vec<String> = ["-o", "x", "--res=75", "--mode", "Gray"].map(String::from).to_vec();
        assert_eq!(super::option(&a, &["-o"]).unwrap(), "x");
        assert_eq!(super::option(&a, &["--res"]).unwrap(), "75");
        assert_eq!(super::option(&a, &["--mode"]).unwrap(), "Gray");
        assert!(super::option(&a, &["--source"]).is_none());
    }
}
