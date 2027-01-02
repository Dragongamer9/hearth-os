//! What this PC is made of, in a few lines for the log (../../LOGS.md): the first thing anybody asks when something is reported. Never a serial
//! number or a hardware address.

use std::path::Path;

fn read(p: std::path::PathBuf) -> String {
    std::fs::read_to_string(p).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn dir(p: std::path::PathBuf) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// What kind of part this is, of those a report is ever about.
fn kind(class: &str) -> Option<&'static str> {
    Some(match class.trim_start_matches("0x").get(..4)? {
        "0300" | "0302" | "0380" => "graphics",
        "0401" | "0403" => "sound",
        "0200" => "network, cable",
        "0280" => "network, Wi-Fi",
        "0106" | "0108" | "0104" => "a drive's controller",
        "0c03" => "USB",
        _ => return None,
    })
}

/// (whether something is amiss, what)
pub fn found(root: &Path) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let dmi = root.join("sys/class/dmi/id");
    let cpu = std::fs::read_to_string(root.join("proc/cpuinfo")).unwrap_or_default();
    let model = cpu.lines().find_map(|l| l.strip_prefix("model name")?.split_once(':').map(|x| x.1.trim().to_string())).unwrap_or_default();
    let memory = std::fs::read_to_string(root.join("proc/meminfo")).unwrap_or_default();
    let mb = memory.lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) >> 10;
    out.push((false, format!("this PC: {} {}, board {}, firmware {} of {}", read(dmi.join("sys_vendor")), read(dmi.join("product_name")), read(dmi.join("board_name")), read(dmi.join("bios_version")), read(dmi.join("bios_date")))));
    out.push((false, format!("processor: {model}, {} threads; memory: {mb} MB", cpu.lines().filter(|l| l.starts_with("processor")).count())));
    let pci = root.join("sys/bus/pci/devices");
    for d in dir(pci.clone()) {
        let at = pci.join(&d);
        let Some(k) = kind(&read(at.join("class"))) else { continue };
        let driver = std::fs::read_link(at.join("driver")).ok().and_then(|l| Some(l.file_name()?.to_string_lossy().into_owned()));
        let id = |f| read(at.join(f)).trim_start_matches("0x").to_string();
        out.push((driver.is_none(), format!("{k}: {}:{} at {d}, {}", id("vendor"), id("device"), driver.map_or("which no driver looks after".into(), |x| format!("driver {x}")))));
    }
    let blocks = root.join("sys/block");
    for b in dir(blocks.clone()) {
        let at = blocks.join(&b);
        let gb = read(at.join("size")).parse::<u64>().unwrap_or(0) * 512 / 1_000_000_000;
        if ["loop", "ram", "zram", "ublk", "dm-", "md", "sr", "fd"].iter().any(|x| b.starts_with(x)) || gb == 0 {
            continue;
        }
        out.push((false, format!("drive {b}: {}, {gb} GB{}", Some(read(at.join("device/model"))).filter(|m| !m.is_empty()).unwrap_or("no model".into()), if read(at.join("removable")) == "1" { ", can be taken out" } else { "" })));
    }
    for c in dir(root.join("sys/class/bluetooth")).into_iter().filter(|c| !c.contains(':')) {
        out.push((false, format!("Bluetooth: {c}")));
    }
    let power = root.join("sys/class/power_supply");
    for p in dir(power.clone()).into_iter().filter(|p| read(power.join(p).join("type")) == "Battery") {
        let at = power.join(&p);
        out.push((false, format!("battery {p}: {} %, {}, {} times charged", read(at.join("capacity")), read(at.join("status")), Some(read(at.join("cycle_count"))).filter(|c| !c.is_empty()).unwrap_or("an unknown number of".into()))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_pc_is_made_of() {
        let r = std::env::temp_dir().join(format!("hearth-found-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        let put = |p: &str, t: &str| {
            let p = r.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        put("sys/class/dmi/id/sys_vendor", "HP\n");
        put("sys/class/dmi/id/product_serial", "5CD0SECRET\n");
        put("proc/cpuinfo", "processor\t: 0\nmodel name\t: AMD Ryzen 5\nprocessor\t: 1\nmodel name\t: AMD Ryzen 5\n");
        put("proc/meminfo", "MemTotal:       16303412 kB\n");
        for (d, class, driver) in [("0000:01:00.0", "0x030000", Some("nvidia")), ("0000:02:00.0", "0x028000", None), ("0000:00:00.0", "0x060000", None)] {
            put(&format!("sys/bus/pci/devices/{d}/class"), class);
            put(&format!("sys/bus/pci/devices/{d}/vendor"), "0x10de\n");
            put(&format!("sys/bus/pci/devices/{d}/device"), "0x2684\n");
            if let Some(x) = driver {
                std::os::unix::fs::symlink(format!("../../../bus/pci/drivers/{x}"), r.join(format!("sys/bus/pci/devices/{d}/driver"))).unwrap();
            }
        }
        put("sys/block/nvme0n1/size", "1953525168\n");
        put("sys/block/nvme0n1/device/model", "Samsung SSD 980   \n");
        put("sys/block/loop0/size", "1953525168\n");
        let v = found(&r);
        let t = v.iter().map(|(bad, l)| format!("{}{l}\n", if *bad { "! " } else { "" })).collect::<String>();
        assert!(t.contains("processor: AMD Ryzen 5, 2 threads; memory: 15921 MB"), "{t}");
        assert!(t.contains("\ngraphics: 10de:2684 at 0000:01:00.0, driver nvidia\n"), "{t}");
        assert!(t.contains("\n! network, Wi-Fi: 10de:2684 at 0000:02:00.0, which no driver looks after\n"), "{t}");
        assert!(t.contains("\ndrive nvme0n1: Samsung SSD 980, 1000 GB\n"), "{t}");
        assert!(!t.contains("SECRET") && !t.contains("loop0") && v.len() == 5, "{t}");
        std::fs::remove_dir_all(&r).unwrap();
    }
}
