//! What's plugged in and may be used: Thunderbolt and USB4 devices (allowed once, always, or forgotten) and USB devices (kept
//! blocked). The kernel has a switch for each ("authorized"); the choices are kept here, and udev runs `hearth-sys plugged KIND
//! PLACE` for a new one, so nothing waits in the background. **Never blocked**: a keyboard, a mouse, a hub, the PC's own ports,
//! and the drive Hearth runs from. A list that can't be read is left as it is, and nothing is blocked or let in because of it.

use crate::store;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

type R<T = ()> = Result<T, String>;
const BOLT: &str = "thunderbolt.json";
const USB: &str = "usb-blocked.json";

fn sys() -> PathBuf {
    store::at("/sys")
}
fn kept(name: &str) -> R<Value> {
    let t = store::read_checked(&store::file(name), |t| serde_json::from_str::<Value>(t).is_ok())?;
    Ok(t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null))
}
fn keep(name: &str, v: &Value) -> R {
    store::write(&store::file(name), &(serde_json::to_string_pretty(v).map_err(|e| e.to_string())? + "\n"))
}
fn switch(d: &Path, on: &str) -> R {
    std::fs::write(d.join("authorized"), on).map_err(|e| format!("the PC didn't do it: {e}"))
}

// ------------------------------------------------------------------ Thunderbolt and USB4

fn routers() -> Vec<PathBuf> {
    std::fs::read_dir(sys().join("bus/thunderbolt/devices")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("unique_id").exists() && p.join("authorized").exists()).collect()
}
fn today() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    // Days to a date (Howard Hinnant's way).
    let z = s / 86400 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64)
}

/// `how`: once, always or forget.
pub fn thunderbolt(uuid: &str, how: &str) -> R {
    if uuid.len() > 40 || !uuid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return Err("that isn't a device".into());
    }
    let mut all = kept(BOLT)?.as_object().cloned().unwrap_or_default();
    if how == "forget" {
        // What's connected stays so until it's unplugged: a drive on it may be in use.
        return if all.remove(uuid).is_some() { keep(BOLT, &Value::Object(all)) } else { Err("that device isn't remembered".into()) };
    }
    let d = routers().into_iter().find(|d| store::read(&d.join("unique_id")) == uuid).ok_or("that device isn't plugged in")?;
    if store::read(&d.join("authorized")) == "0" {
        switch(&d, "1")?;
    }
    if how == "always" {
        all.insert(uuid.into(), json!({"name": store::read(&d.join("device_name")), "vendor": store::read(&d.join("vendor_name")), "policy": "auto", "when": today()}));
        keep(BOLT, &Value::Object(all))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ USB

fn place(path: &str) -> R<PathBuf> {
    if path.is_empty() || path.starts_with("usb") || !path.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'.') {
        return Err("that isn't a USB device".into());
    }
    let d = sys().join("bus/usb/devices").join(path);
    if d.join("idVendor").exists() { Ok(d) } else { Err("that device isn't plugged in any more".into()) }
}

/// Why it can't be blocked, if so.
fn needed(d: &Path, hearths: &[String]) -> Option<&'static str> {
    if store::read(&d.join("bDeviceClass")) == "09" {
        return Some("A hub can't be blocked: everything plugged into it would go too.");
    }
    let real = std::fs::canonicalize(d).unwrap_or(d.to_path_buf());
    for i in std::fs::read_dir(&real).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("bInterfaceClass").exists()) {
        let r = |f: &str| store::read(&i.join(f));
        if r("bInterfaceClass") == "03" && matches!(r("bInterfaceProtocol").as_str(), "01" | "02") {
            return Some("A keyboard or a mouse can't be blocked: you could be locked out.");
        }
    }
    let on_it = |disk: &String| std::fs::canonicalize(sys().join("class/block").join(disk)).is_ok_and(|p| p.starts_with(&real));
    hearths.iter().any(on_it).then_some("Hearth runs from this drive, so it can't be blocked.")
}

fn same(k: &Value, d: &Path) -> bool {
    [("vendor", "idVendor"), ("product", "idProduct"), ("serial", "serial")].iter().all(|(a, b)| k[*a].as_str() == Some(store::read(&d.join(b)).as_str()))
}

fn hearths() -> Vec<String> {
    crate::format::Pc::now().hearths().into_iter().collect()
}

/// `how`: block (and keep it so), once, or always.
pub fn usb(path: &str, how: &str) -> R {
    usb_with(path, how, &hearths())
}
fn usb_with(path: &str, how: &str, hearths: &[String]) -> R {
    let d = place(path)?;
    let mut all = kept(USB)?.as_array().cloned().unwrap_or_default();
    if how == "block" {
        if let Some(why) = needed(&d, hearths) {
            return Err(why.into());
        }
        if !all.iter().any(|k| same(k, &d)) {
            let r = |f: &str| store::read(&d.join(f));
            all.push(json!({"vendor": r("idVendor"), "product": r("idProduct"), "serial": r("serial"), "name": r("product"), "when": today()}));
            keep(USB, &Value::Array(all))?;
        }
        return switch(&d, "0");
    }
    if how == "always" && all.iter().any(|k| same(k, &d)) {
        all.retain(|k| !same(k, &d));
        keep(USB, &Value::Array(all))?;
    }
    if store::read(&d.join("authorized")) == "0" { switch(&d, "1") } else { Ok(()) }
}

/// udev: something was plugged in (DEVPATH, as the kernel says it).
pub fn plugged(args: &[String]) -> R {
    let [kind, path] = args else { return Err("hearth-sys plugged thunderbolt|usb PLACE".into()) };
    let name = path.rsplit('/').next().unwrap_or("");
    if kind == "thunderbolt" {
        let d = sys().join("bus/thunderbolt/devices").join(name);
        let uuid = store::read(&d.join("unique_id"));
        let known: Map<String, Value> = kept(BOLT)?.as_object().cloned().unwrap_or_default();
        if known.get(&uuid).is_some_and(|k| k["policy"] == "auto") && store::read(&d.join("authorized")) == "0" {
            switch(&d, "1")?;
            println!("{name}: let in, it's always allowed");
        }
        return Ok(());
    }
    let d = place(name)?;
    if kept(USB)?.as_array().is_some_and(|a| a.iter().any(|k| same(k, &d))) && needed(&d, &hearths()).is_none() {
        switch(&d, "0")?;
        println!("{name}: blocked, as chosen");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dock_and_a_stick() {
        let root = std::env::temp_dir().join(format!("hearth-plugged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::env::set_var("HEARTH_SYS_ROOT", &root);
        let put = |f: &str, t: &str| {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        let is = |f: &str| store::read(&root.join(f));
        let id = "d0010000-0070-6508-a26b-0c0820c0e007";
        for (f, t) in [("unique_id", id), ("authorized", "0"), ("device_name", "TS4"), ("vendor_name", "CalDigit")] {
            put(&format!("sys/bus/thunderbolt/devices/0-1/{f}"), t);
        }
        let dock = "sys/bus/thunderbolt/devices/0-1/authorized";
        assert!(thunderbolt("../x", "once").is_err() && thunderbolt("aa", "once").is_err());
        let here = || plugged(&["thunderbolt".into(), "/devices/pci/domain0/0-0/0-1".into()]).unwrap();
        thunderbolt(id, "once").unwrap();
        assert_eq!(is(dock), "1");
        put("sys/bus/thunderbolt/devices/0-1/authorized", "0");
        here();
        assert_eq!(is(dock), "0", "once is once");
        thunderbolt(id, "always").unwrap();
        put("sys/bus/thunderbolt/devices/0-1/authorized", "0");
        here();
        assert_eq!(is(dock), "1", "always, also when it's plugged in again");
        thunderbolt(id, "forget").unwrap();
        put("sys/bus/thunderbolt/devices/0-1/authorized", "0");
        here();
        assert_eq!(is(dock), "0", "forgotten");

        for (d, class, i, proto) in [("1-1", "00", "08", "50"), ("1-2", "00", "03", "01"), ("1-3", "09", "09", "00"), ("1-4", "00", "08", "50")] {
            for (f, t) in [("idVendor", "0781"), ("idProduct", d), ("serial", "s"), ("product", "Thing"), ("authorized", "1"), ("bDeviceClass", class)] {
                put(&format!("sys/bus/usb/devices/{d}/{f}"), t);
            }
            put(&format!("sys/bus/usb/devices/{d}/{d}:1.0/bInterfaceClass"), i);
            put(&format!("sys/bus/usb/devices/{d}/{d}:1.0/bInterfaceProtocol"), proto);
        }
        std::fs::create_dir_all(root.join("sys/bus/usb/devices/1-4/1-4:1.0/host0/sda")).unwrap();
        std::fs::create_dir_all(root.join("sys/class/block")).unwrap();
        std::os::unix::fs::symlink(root.join("sys/bus/usb/devices/1-4/1-4:1.0/host0/sda"), root.join("sys/class/block/sda")).unwrap();
        let ours = ["sda".to_string()];
        for d in ["1-2", "1-3", "1-4"] {
            assert!(usb_with(d, "block", &ours).is_err(), "{d}");
            assert_eq!(is(&format!("sys/bus/usb/devices/{d}/authorized")), "1");
        }
        assert!(usb_with("../../x", "block", &ours).is_err() && usb_with("usb1", "block", &ours).is_err());
        let stick = "sys/bus/usb/devices/1-1/authorized";
        let again = || {
            put(stick, "1");
            plugged(&["usb".into(), "/devices/pci/usb1/1-1".into()]).unwrap();
        };
        again();
        assert_eq!(is(stick), "1", "nothing is blocked by itself");
        usb_with("1-1", "block", &ours).unwrap();
        assert_eq!(is(stick), "0");
        again();
        assert_eq!(is(stick), "0", "still blocked when it's plugged in again");
        usb_with("1-1", "once", &ours).unwrap();
        assert_eq!(is(stick), "1");
        again();
        assert_eq!(is(stick), "0", "once is once");
        usb_with("1-1", "always", &ours).unwrap();
        again();
        assert_eq!(is(stick), "1");
        // A list that's damaged is left as it is, and nothing is done for it.
        put("var/lib/hearth/system/usb-blocked.json", "\0\0");
        put("var/lib/hearth/system/usb-blocked.json.bak", "x");
        assert!(usb_with("1-1", "block", &ours).is_err());
        assert_eq!((is("var/lib/hearth/system/usb-blocked.json.bak"), is(stick)), ("x".into(), "1".into()));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_date() {
        let t = today();
        assert!(t.len() == 10 && t.starts_with("20") && t.as_bytes()[4] == b'-', "{t}");
    }
}
