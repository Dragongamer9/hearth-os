//! `lsusb`: what's plugged in, by name. The names come from the device itself, or udev's own list of makers and products.
//! `usbguard`: which USB devices may be used: the kernel's switch for each (authorized). One that's blocked stays blocked when it's
//! plugged in again (hearth-sys keeps the list and turns it off as it's plugged in); nothing is blocked by itself, and a keyboard,
//! a mouse, a hub and the drive Hearth runs from never are. No service of its own.

use crate::{ask_system, names, read, R};
use serde_json::Value;

pub const KEPT: &str = "/var/lib/hearth/system/usb-blocked.json";

#[derive(Debug, PartialEq)]
struct Device {
    path: String,
    bus: u32,
    number: u32,
    id: String,
    name: String,
    serial: String,
    allowed: bool,
    root: bool,
}

/// udev's names for a device number (189 is the kernel's number for USB devices).
fn known(run: &str, minor: u32) -> (String, String) {
    let t = read(format!("{run}/udev/data/c189:{minor}"));
    let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
    (g("E:ID_VENDOR_FROM_DATABASE="), g("E:ID_MODEL_FROM_DATABASE="))
}

fn devices(sys: &str, run: &str) -> Vec<Device> {
    let b = format!("{sys}/bus/usb/devices");
    let mut v: Vec<Device> = names(&b).into_iter().filter(|n| !n.contains(':')).filter_map(|n| {
        let r = |f: &str| read(format!("{b}/{n}/{f}"));
        let (bus, number) = (r("busnum").parse().ok()?, r("devnum").parse().ok()?);
        let (maker, model) = known(run, (bus - 1) * 128 + number - 1);
        let (own_maker, own_model) = (r("manufacturer"), r("product"));
        let maker = if maker.is_empty() { own_maker } else { maker };
        let model = if own_model.is_empty() || (!model.is_empty() && own_model == r("idProduct")) { model } else { own_model };
        let name = if maker.is_empty() || model.starts_with(&maker) { model } else { format!("{maker} {model}").trim().to_string() };
        Some(Device { root: n.starts_with("usb"), id: format!("{}:{}", r("idVendor"), r("idProduct")), serial: r("serial"), allowed: r("authorized") != "0", path: n, bus, number, name })
    }).collect();
    v.sort_by_key(|d| (d.bus, d.number));
    v
}

pub fn list(_: &[String]) -> R {
    for d in devices("/sys", "/run") {
        println!("Bus {:03} Device {:03}: ID {} {}", d.bus, d.number, d.id, d.name);
    }
    Ok(())
}

/// A number for each device that stays the same while it's plugged in.
fn number(d: &Device) -> u32 {
    d.bus * 1000 + d.number
}

fn line(d: &Device) -> String {
    let q = |s: &str| s.replace(['"', '\\', '\n'], " ");
    format!("{}: {} id {} serial \"{}\" name \"{}\" via-port \"{}\"", number(d), if d.allowed { "allow" } else { "block" }, d.id, q(&d.serial), q(&d.name), d.path)
}

pub fn guard(args: &[String]) -> R {
    let all = devices("/sys", "/run");
    let always = args.iter().any(|a| a == "-p" || a == "--permanent");
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let which = |n: &str| -> R<&Device> { Ok(all.iter().find(|d| number(d).to_string() == n).ok_or("that device isn't plugged in any more")?) };
    match words[..] {
        ["list-devices"] => all.iter().filter(|d| !d.root).for_each(|d| println!("{}", line(d))),
        ["allow-device", n] => ask_system("Usb", &which(n)?.path, if always { "always" } else { "once" })?,
        ["block-device", n] => ask_system("Usb", &which(n)?.path, "block")?,
        ["list-rules"] => {
            let kept: Value = serde_json::from_str(&read(KEPT)).unwrap_or(Value::Null);
            for (i, k) in kept.as_array().into_iter().flatten().enumerate() {
                println!("{}: block id {}:{} name \"{}\"", i + 1, k["vendor"].as_str().unwrap_or(""), k["product"].as_str().unwrap_or(""), k["name"].as_str().unwrap_or(""));
            }
        }
        _ => return Err("usbguard list-devices | allow-device [-p] ID | block-device ID | list-rules".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_from_the_device_and_from_udevs_list() {
        let d = std::env::temp_dir().join(format!("hearth-usb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (f, t) in [
            ("sys/bus/usb/devices/usb1/busnum", "1"), ("sys/bus/usb/devices/usb1/devnum", "1"), ("sys/bus/usb/devices/usb1/idVendor", "1d6b"), ("sys/bus/usb/devices/usb1/idProduct", "0002"), ("sys/bus/usb/devices/usb1/product", "xHCI Host Controller"),
            ("sys/bus/usb/devices/1-2/busnum", "1"), ("sys/bus/usb/devices/1-2/devnum", "4"), ("sys/bus/usb/devices/1-2/idVendor", "046d"), ("sys/bus/usb/devices/1-2/idProduct", "c52b"), ("sys/bus/usb/devices/1-2/authorized", "0"),
            ("sys/bus/usb/devices/1-2:1.0/bInterfaceClass", "03"),
            ("run/udev/data/c189:3", "N:bus/usb/001/004\nE:ID_VENDOR_FROM_DATABASE=Logitech, Inc.\nE:ID_MODEL_FROM_DATABASE=Unifying Receiver"),
        ] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, format!("{t}\n")).unwrap();
        }
        let v = devices(&d.join("sys").to_string_lossy(), &d.join("run").to_string_lossy());
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].name, "Logitech, Inc. Unifying Receiver");
        assert_eq!(line(&v[1]), "1004: block id 046d:c52b serial \"\" name \"Logitech, Inc. Unifying Receiver\" via-port \"1-2\"");
        assert!(v[0].root);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
