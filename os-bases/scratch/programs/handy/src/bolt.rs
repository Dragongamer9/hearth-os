//! `boltctl`: Thunderbolt and USB4 docks, drives and screens. What's plugged in is the kernel's own word (sysfs); which ones are
//! always allowed is hearth-sys's list, which lets them in when they're plugged in (services/hearth-sys/src/plugged.rs). There's no
//! service of its own: nothing runs for it.

use crate::{ask_system, names, read, R};
use serde_json::Value;

pub const KEPT: &str = "/var/lib/hearth/system/thunderbolt.json";

fn generation(d: &str) -> String {
    match read(format!("{d}/generation")).as_str() {
        "4" => "USB4".into(),
        "" => String::new(),
        n => format!("Thunderbolt {n}"),
    }
}

/// The devices, as boltctl writes them (hearth-thunderbolt reads its lines), and the ports' security. None: no Thunderbolt here.
fn all(sys: &str, kept: &Value) -> Option<(String, String)> {
    let b = format!("{sys}/bus/thunderbolt/devices");
    let there = names(&b);
    let security = there.iter().find(|n| n.starts_with("domain")).map(|n| read(format!("{b}/{n}/security")))?;
    let mut out = String::new();
    let mut seen = Vec::new();
    let mut one = |uuid: &str, name: &str, vendor: &str, generation: &str, status: &str| {
        let k = &kept[uuid];
        let stored = match k["when"].as_str() {
            Some(w) => format!("{w}\n      ├─ policy:     {}\n      └─ key:        no", k["policy"].as_str().unwrap_or("auto")),
            None => "no".into(),
        };
        out += &format!(" ● {vendor} {name}\n   ├─ type:          peripheral\n   ├─ name:          {name}\n   ├─ vendor:        {vendor}\n   ├─ uuid:          {uuid}\n   ├─ generation:    {generation}\n   ├─ status:        {status}\n   └─ stored:        {stored}\n\n");
    };
    for n in &there {
        // A router with a name: "0-1", "0-301"; "0-0" is the PC's own.
        let d = format!("{b}/{n}");
        let uuid = read(format!("{d}/unique_id"));
        if uuid.is_empty() || n.ends_with("-0") || n.contains(':') || n.contains('.') {
            continue;
        }
        let ok = !matches!(read(format!("{d}/authorized")).as_str(), "" | "0");
        one(&uuid, &read(format!("{d}/device_name")), &read(format!("{d}/vendor_name")), &generation(&d), if ok { "authorized" } else { "connected" });
        seen.push(uuid);
    }
    for (uuid, k) in kept.as_object().into_iter().flatten().filter(|(u, _)| !seen.contains(u)) {
        one(uuid, k["name"].as_str().unwrap_or("Device"), k["vendor"].as_str().unwrap_or(""), "", "disconnected");
    }
    Some((out, security))
}

pub fn command(args: &[String]) -> R {
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
    let kept = serde_json::from_str(&read(KEPT)).unwrap_or(Value::Null);
    let none = "This PC has no Thunderbolt or USB4 ports";
    match words[..] {
        ["list"] => print!("{}", all("/sys", &kept).ok_or(none)?.0),
        ["domains"] => println!(" ● domain0\n   └─ security:     {}", all("/sys", &kept).ok_or(none)?.1),
        ["authorize", uuid] => ask_system("Thunderbolt", uuid, "once")?,
        // (enroll --policy auto UUID)
        ["enroll", .., uuid] => ask_system("Thunderbolt", uuid, "always")?,
        ["forget", uuid] => ask_system("Thunderbolt", uuid, "forget")?,
        _ => return Err("boltctl list | domains | authorize UUID | enroll --policy auto UUID | forget UUID".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dock_that_waits_and_one_that_is_remembered() {
        let d = std::env::temp_dir().join(format!("hearth-bolt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = d.to_string_lossy().to_string();
        assert!(all(&s, &Value::Null).is_none(), "no ports at all is said");
        for (f, t) in [("domain0/security", "user"), ("0-0/unique_id", "host"), ("0-1/unique_id", "d0010000-0070-6508-a26b-0c0820c0e007"), ("0-1/device_name", "TS4"), ("0-1/vendor_name", "CalDigit, Inc."), ("0-1/authorized", "0"), ("0-1/generation", "4")] {
            let p = d.join("bus/thunderbolt/devices").join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, format!("{t}\n")).unwrap();
        }
        let kept = serde_json::json!({"aaaaaaaa-0000-0000-0000-000000000000": {"name": "Case", "vendor": "Razer", "policy": "auto", "when": "2026-12-26"}});
        let (t, sec) = all(&s, &kept).unwrap();
        // Read by the helper itself: hearth-thunderbolt's own reader, in test_programs.py.
        println!("BOLT-LIST\n{t}BOLT-END");
        assert_eq!(sec, "user");
        assert!(t.contains("uuid:          d0010000") && t.contains("status:        connected") && t.contains("status:        disconnected") && !t.contains("host"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
