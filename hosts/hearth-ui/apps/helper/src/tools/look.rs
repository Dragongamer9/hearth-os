//! The tools that only look. Each answers on any PC: what isn't there is said in the answer ("found": false, with
//! why), never an error and never a guess (red flags 18 and 22).

use crate::steam;
use serde_json::{json, Value};
use std::path::Path;

fn read(p: &str) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

/// A value from /etc/os-release's text (quotes taken off).
pub fn os_release_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

/// A number of kB from /proc/meminfo's text, in whole GB (rounded to the nearest).
pub fn meminfo_gb(text: &str, key: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.starts_with(&format!("{key}:")))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some((kb + 524_288) / 1_048_576)
}

/// The processor's name from /proc/cpuinfo's text.
pub fn cpu_name(text: &str) -> Option<String> {
    text.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string())
}

pub fn pc_facts(_: &Value) -> Result<Value, String> {
    let os = read("/etc/os-release");
    let mem = read("/proc/meminfo");
    let cpu = read("/proc/cpuinfo");
    let hearth = ["/usr/share/nimbus/version", "/usr/lib/hearth-release"].iter().map(|p| read(p).trim().to_string()).find(|s| s.starts_with(|c: char| c.is_ascii_digit()));
    Ok(json!({
        "linux": os_release_value(&os, "PRETTY_NAME"),
        "kernel": read("/proc/sys/kernel/osrelease").trim(),
        "memory_gb": meminfo_gb(&mem, "MemTotal"),
        "memory_free_gb": meminfo_gb(&mem, "MemAvailable"),
        "processor": cpu_name(&cpu),
        "processors": cpu.lines().filter(|l| l.starts_with("processor")).count(),
        "hearth": hearth,
        "hearth_is": "the Hearth OS this PC was installed or last system-updated with; each part below updates by itself from the Hearth Store and is usually newer",
        "hearth_parts": parts(&hearth_ui::paths::home().join(".local/share/hearth/parts")),
        "name": read("/proc/sys/kernel/hostname").trim(),
    }))
}

/// The Hearth Store parts installed for this person, with the version of each ({"mantel": "1.18.12", ...}): the
/// owner's PC said "hearth 1.18.0" while its parts were at 1.18.1 to 1.18.12 (Dec 8, 2026), which read as out of date.
pub fn parts(dir: &Path) -> Value {
    let mut out = serde_json::Map::new();
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    for n in names {
        let v: Value = serde_json::from_str(&read(&dir.join(&n).join("part.json").to_string_lossy())).unwrap_or(Value::Null);
        if let Some(ver) = v.get("version").and_then(Value::as_str) {
            out.insert(n, json!(ver));
        }
    }
    Value::Object(out)
}

/// Is `target` on a drive that isn't plugged in: the mount that holds it is only the automounter's waiting place
/// (autofs) with nothing mounted on it. Told from /proc/mounts' text alone; asking the folder itself is what waits
/// (the owner's /var/mnt/games-Games: 5 seconds, then "No such device"). The same rule as the Mod Manager's
/// organizer/start.rs; to be one function in hearth-ui when the two branches meet.
pub fn unplugged(target: &Path, mounts: &str) -> bool {
    let mut best: Option<(usize, bool)> = None;
    for l in mounts.lines() {
        let mut f = l.split(' ');
        let (Some(_dev), Some(at), Some(kind)) = (f.next(), f.next(), f.next()) else { continue };
        let at = at.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
        if !target.starts_with(Path::new(&at)) {
            continue;
        }
        let depth = Path::new(&at).components().count();
        if best.map(|(d, _)| depth >= d).unwrap_or(true) {
            best = Some((depth, kind == "autofs"));
        }
    }
    best.map(|(_, waiting)| waiting).unwrap_or(false)
}

/// A PCI maker id as a name.
pub fn maker(vendor: &str) -> &'static str {
    match vendor.trim().trim_start_matches("0x").to_ascii_lowercase().as_str() {
        "1002" => "AMD",
        "8086" => "Intel",
        "10de" => "Nvidia",
        "1af4" => "a virtual machine's",
        _ => "another maker's",
    }
}

pub fn graphics(_: &Value) -> Result<Value, String> {
    let mut cards = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.strip_prefix("card").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))).collect();
        names.sort();
        for n in names {
            let dev = format!("/sys/class/drm/{n}/device");
            let driver = std::fs::read_link(format!("{dev}/driver")).ok().and_then(|p| p.file_name().map(|d| d.to_string_lossy().into_owned())).unwrap_or_default();
            let vendor = read(&format!("{dev}/vendor"));
            cards.push(json!({
                "card": n,
                "maker": if vendor.trim().is_empty() { "not a real card (the firmware's screen)" } else { maker(&vendor) },
                "driver": if driver.is_empty() { Value::Null } else { Value::String(driver) },
                "device_id": read(&format!("{dev}/device")).trim(),
            }));
        }
    }
    let nvidia = read("/proc/driver/nvidia/version");
    Ok(json!({
        "found": !cards.is_empty(),
        "cards": cards,
        "nvidia_own_driver": nvidia.lines().next().map(str::trim).filter(|l| !l.is_empty()),
    }))
}

/// Free and total room where a path is, in GB (None: the path isn't there or can't be asked).
pub fn room(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let block = s.f_frsize as u64;
    const GB: u64 = 1 << 30;
    Some(((s.f_bavail as u64).saturating_mul(block) / GB, (s.f_blocks as u64).saturating_mul(block) / GB))
}

/// The places with each real folder once: Steam's folder is often reachable by two names (`~/.steam/root` is a link
/// to `~/.local/share/Steam`), and that is one library, not two (found on the owner's PC, Dec 8, 2026). The first
/// name given is the one kept; a place that isn't there is kept as it is, to be reported as not found.
fn distinct<'a>(places: Vec<(&'a str, std::path::PathBuf)>) -> Vec<(&'a str, std::path::PathBuf)> {
    let mut real: Vec<std::path::PathBuf> = Vec::new();
    let mut out = Vec::new();
    for (what, p) in places {
        let r = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if real.contains(&r) {
            continue;
        }
        real.push(r);
        out.push((what, p));
    }
    out
}

pub fn free_space(_: &Value) -> Result<Value, String> {
    let home = hearth_ui::paths::home();
    let mut places = vec![("the system", std::path::PathBuf::from("/")), ("your files", home.clone())];
    for (i, lib) in steam::libraries(&steam::roots()).into_iter().enumerate() {
        places.push((if i == 0 { "Steam's games" } else { "another Steam library" }, lib));
    }
    let mut out = Vec::new();
    let mut seen: Vec<(u64, u64)> = Vec::new();
    // A library on a drive that isn't plugged in is said so, without touching it (touching it waits on the drive).
    let mounts = read("/proc/mounts");
    let (away, places): (Vec<_>, Vec<_>) = places.into_iter().partition(|(_, p)| unplugged(p, &mounts));
    for (what, p) in away {
        out.push(json!({"what": what, "path": p, "found": false, "why": "its drive isn't plugged in or isn't mounted right now, so the games on it can't be seen or started"}));
    }
    for (what, p) in distinct(places) {
        match room(&p) {
            Some(r) => {
                // the same disk shows once
                let same = seen.contains(&r);
                seen.push(r);
                out.push(json!({"what": what, "path": p, "free_gb": r.0, "size_gb": r.1, "same_disk_as_above": same}));
            }
            None => out.push(json!({"what": what, "path": p, "found": false})),
        }
    }
    Ok(json!({ "places": out }))
}

pub fn steam_games(args: &Value) -> Result<Value, String> {
    let want = args.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
    let roots = steam::roots();
    if roots.is_empty() {
        return Ok(json!({"found": false, "why": "Steam isn't set up for this person on this PC (no Steam folder)", "games": []}));
    }
    let libs = steam::libraries(&roots);
    let picks = steam::mapping(&roots);
    let options = super::change::launch_options();
    let games: Vec<Value> = steam::games(&libs)
        .into_iter()
        .filter(|g| want.is_empty() || g.name.to_lowercase().contains(&want))
        .map(|g| {
            let set = picks.iter().find(|(app, _)| *app == g.app).map(|(_, tool)| tool.clone());
            json!({
                "app": g.app,
                "name": g.name,
                "proton_set_to": set.unwrap_or_else(|| "Steam's own pick".into()),
                "launch_options": options.iter().find(|(app, _)| *app == g.app).map(|(_, o)| o.clone()).unwrap_or_default(),
                "proton_last_ran_with": if g.ran_with.is_empty() { Value::Null } else { Value::String(g.ran_with) },
            })
        })
        .collect();
    Ok(json!({"found": true, "steam_is_open": steam::running(), "count": games.len(), "games": games}))
}

/// The last `lines` lines of `text` that have `has` (any case; empty: every line).
pub fn tail(text: &str, has: &str, lines: usize) -> Vec<String> {
    let has = has.to_lowercase();
    let kept: Vec<&str> = text.lines().filter(|l| has.is_empty() || l.to_lowercase().contains(&has)).collect();
    kept[kept.len().saturating_sub(lines)..].iter().map(|l| l.to_string()).collect()
}

pub fn hearth_log(args: &Value) -> Result<Value, String> {
    let has = args.get("has").and_then(Value::as_str).unwrap_or("");
    let lines = args.get("lines").and_then(Value::as_u64).unwrap_or(80).clamp(1, 400) as usize;
    let path = hearth_ui::paths::home().join(".local/share/nimbus/bridge.log");
    match std::fs::read(&path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let got = tail(&text, has, lines);
            Ok(json!({"found": true, "path": path, "lines": got, "of": text.lines().count()}))
        }
        Err(e) => Ok(json!({"found": false, "path": path, "why": format!("Hearth's log couldn't be read: {e}"), "lines": []})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_reachable_by_two_names_is_listed_once() {
        // the owner's PC, Dec 8: ~/.steam/root is a link to ~/.local/share/Steam, and free_space showed two libraries
        let d = std::env::temp_dir().join(format!("hearth-helper-distinct-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("real/Steam")).unwrap();
        std::os::unix::fs::symlink(d.join("real/Steam"), d.join("link")).unwrap();
        let got = distinct(vec![("Steam's games", d.join("link")), ("another Steam library", d.join("real/Steam")), ("a second disk", d.join("real")), ("gone", d.join("nope")), ("gone again", d.join("nope"))]);
        let names: Vec<&str> = got.iter().map(|(w, _)| *w).collect();
        assert_eq!(names, ["Steam's games", "a second disk", "gone"]);
        assert_eq!(got[0].1, d.join("link"), "the first name given is the one shown");
    }

    #[test]
    fn facts_are_read_from_the_systems_own_files() {
        let os = "NAME=\"Debian GNU/Linux\"\nPRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nID=debian\n";
        assert_eq!(os_release_value(os, "PRETTY_NAME").as_deref(), Some("Debian GNU/Linux 13 (trixie)"));
        assert_eq!(os_release_value(os, "ID").as_deref(), Some("debian"));
        assert_eq!(os_release_value(os, "VERSION"), None);
        let mem = "MemTotal:       16271116 kB\nMemFree:          812345 kB\nMemAvailable:    9437184 kB\n";
        assert_eq!(meminfo_gb(mem, "MemTotal"), Some(16), "16271116 kB is a 16 GB PC");
        assert_eq!(meminfo_gb(mem, "MemAvailable"), Some(9));
        assert_eq!(meminfo_gb(mem, "SwapTotal"), None);
        assert_eq!(cpu_name("processor\t: 0\nmodel name\t: AMD Ryzen 7 7840HS w/ Radeon 780M Graphics\n").as_deref(), Some("AMD Ryzen 7 7840HS w/ Radeon 780M Graphics"));
    }

    #[test]
    fn a_cards_maker_is_named() {
        assert_eq!(maker("0x1002\n"), "AMD");
        assert_eq!(maker("0x8086"), "Intel");
        assert_eq!(maker("0x10DE"), "Nvidia");
        assert_eq!(maker("0x1234"), "another maker's");
    }

    #[test]
    fn the_logs_end_with_only_the_lines_asked_for() {
        let text = "1 [store] opened\n2 [remote-play] couldn't play on chris-hearth at step tunnel: closed\n3 [store] closed\n4 [Remote-Play] asked chris-hearth\n";
        assert_eq!(tail(text, "", 2), vec!["3 [store] closed", "4 [Remote-Play] asked chris-hearth"]);
        assert_eq!(tail(text, "remote-play", 10).len(), 2, "any case");
        assert_eq!(tail(text, "remote-play", 1), vec!["4 [Remote-Play] asked chris-hearth"]);
        assert!(tail(text, "nothing like this", 5).is_empty());
        assert!(tail("", "", 5).is_empty());
    }

    #[test]
    fn room_is_known_for_a_folder_that_is_there_and_not_for_one_that_isnt() {
        let (free, size) = room(Path::new("/")).expect("/ is always there");
        assert!(size >= free);
        assert_eq!(room(Path::new("/no/such/folder/anywhere")), None);
    }

    #[test]
    fn a_drive_that_isnt_plugged_in_is_said_without_touching_it() {
        // the owner's PC, Dec 8, 2026: a second Steam library on a USB drive that wasn't there
        let mounts = "/dev/nvme0n1p3 / ext4 rw 0 0\nsystemd-1 /var/mnt/games-Games autofs rw 0 0\nsystemd-1 /var/mnt/My\\040Drive autofs rw 0 0\n/dev/sda1 /var/mnt/My\\040Drive ext4 rw 0 0\n";
        assert!(unplugged(Path::new("/var/mnt/games-Games/SteamLibrary"), mounts));
        assert!(!unplugged(Path::new("/var/mnt/My Drive/SteamLibrary"), mounts), "the same kind of mount with its drive there");
        assert!(!unplugged(Path::new("/home/chris/.local/share/Steam"), mounts));
        assert!(!unplugged(Path::new("/var/mnt/games-Games-2"), mounts));
    }

    #[test]
    fn the_parts_from_the_store_are_listed_with_their_versions() {
        let dir = std::env::temp_dir().join(format!("hearth-helper-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, text) in [("mantel", "{\"id\": \"mantel\", \"version\": \"1.18.12\"}"), ("hearth-helper", "{\"version\": \"1.18.1\"}"), ("broken", "{ not json")] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("part.json"), text).unwrap();
        }
        std::fs::create_dir_all(dir.join("empty")).unwrap();
        assert_eq!(parts(&dir), json!({"hearth-helper": "1.18.1", "mantel": "1.18.12"}));
        assert_eq!(parts(Path::new("/no/such/folder")), json!({}));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
