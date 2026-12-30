//! hearth-drives: gives every drive you plug in its letter (D: to Y:, the same one every time) and opens it at
//! /run/media/<letter> (drives.rs: the Debian edition's rules and file). A service of hearth-init's; looks every
//! second, so a drive plugged in or taken out shows up at once.
//!
//!   hearth-drives          keeps watching
//!   hearth-drives once     looks once and ends (tests)
//!   hearth-drives kept     the drives with a fixed place (/etc/fstab, /var/mnt): each opened there as soon as it's found, for up to a minute

use std::path::Path;

use hearth_init::drives::{self, Drive, Letters};
use hearth_init::{etc, keep};

/// Whose drives they are: the person signed in at this PC's screen; until somebody is, this PC's first person. While the
/// one before is still signed in too, they stay theirs.
fn whose(before: Option<&etc::Person>) -> etc::Person {
    let people = etc::people(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
    let seat = std::fs::read_to_string("/run/systemd/seats/seat0").unwrap_or_default();
    let active = seat.lines().find_map(|l| l.strip_prefix("ACTIVE_UID=")).and_then(|u| u.trim().parse::<u32>().ok());
    if let Some(b) = before.filter(|b| people.iter().any(|p| p.uid == b.uid && p.name == b.name)) {
        if active == Some(b.uid) || active.is_none_or(|a| !people.iter().any(|p| p.uid == a)) || Path::new(&format!("/run/user/{}", b.uid)).exists() {
            return people.into_iter().find(|p| p.uid == b.uid).unwrap_or_else(stand_in);
        }
    }
    let at = active.and_then(|a| people.iter().position(|p| p.uid == a)).unwrap_or(0);
    people.into_iter().nth(at).unwrap_or_else(stand_in)
}

fn stand_in() -> etc::Person {
    etc::Person { name: "hearth".into(), uid: 1000, gid: 1000 }
}

fn cmdline_has(word: &str) -> bool {
    std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == word)
}

/// Home server's drives. Nothing waits for them: a slow one comes when it's there, a missing one is said and left.
fn kept() {
    if keep::from_stick() {
        return println!("[hearth-drives] Home server's drives stay closed while Hearth runs from the USB stick");
    }
    let mut todo = drives::kept(&std::fs::read_to_string("/etc/fstab").unwrap_or_default());
    let mut why: Vec<String> = vec!["it isn't plugged in".into(); todo.len()];
    for second in 0..60 {
        let mut i = 0;
        while i < todo.len() {
            let k = &todo[i];
            let _ = std::fs::create_dir_all(&k.target);
            let mut c = std::process::Command::new("/bin/mount");
            c.args(["-t", &k.kind]);
            if !k.options.is_empty() {
                c.args(["-o", &k.options]);
            }
            match c.args([&k.source, &k.target]).output() {
                Ok(o) if o.status.success() => {
                    println!("[hearth-drives] {} is open after {second} s", k.target);
                    todo.remove(i);
                    why.remove(i);
                    continue;
                }
                Ok(o) => why[i] = String::from_utf8_lossy(&o.stderr).trim().to_string(),
                Err(e) => why[i] = e.to_string(),
            }
            i += 1;
        }
        if todo.is_empty() {
            return;
        }
        // Half of a mirror: its other drive had time enough to come. Read only, so nothing is written that the other one wouldn't have.
        if second == 40 {
            todo.retain(|k| {
                if k.kind != "btrfs" {
                    return true;
                }
                let o = if k.options.is_empty() { "degraded,ro".to_string() } else { format!("{},degraded,ro", k.options) };
                let open = std::process::Command::new("/bin/mount").args(["-t", "btrfs", "-o", &o, &k.source, &k.target]).output().is_ok_and(|o| o.status.success());
                if open {
                    println!("[hearth-drives] {} is open read only: a drive of its mirror is missing", k.target);
                }
                !open
            });
            why.resize(todo.len(), "it isn't plugged in".into());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    for (k, w) in todo.iter().zip(&why) {
        println!("[hearth-drives] {} couldn't be opened: {w}", k.target);
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("kept") {
        return kept();
    }
    // From the USB stick this PC's own drives are locked first (keep.rs). While the installer is up nothing is opened at all.
    if cmdline_has("hearth.installer=1") || cmdline_has("hearth.recovery=1") {
        // ("Try it first" picked in the installer: on as from the stick's start menu)
        while !std::path::Path::new("/run/hearth/trying").exists() {
            for l in keep::lock_others() {
                println!("[hearth-drives] {l}");
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    let once = std::env::args().nth(1).as_deref() == Some("once");
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    // The test's update disk is read by hearth-update itself.
    let mut skip: Vec<String> = cmdline.split_whitespace().filter_map(|w| w.strip_prefix("hearth.test.update=")).map(str::to_string).collect();
    skip.extend(hearth_init::home::device());
    let mut me = whose(None);
    let mut file = Letters::file(&Path::new("/home").join(&me.name));
    // Where Hearth Files looks for drives (its media folder: /run/media/<you>, as on the Debian edition).
    let mut media = Path::new("/run/media").join(&me.name);
    let (mut letters, said) = Letters::load(&file);
    if let Some(s) = said {
        println!("[hearth-drives] {s}");
    }
    let mut here: Vec<Drive> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    // Closed by the person (Eject in Files, Disks): left closed until it's taken out or formatted anew.
    // With how much had been written to it then, which tells a format without reading the drive again and again.
    let mut closed: Vec<(Drive, u64)> = Vec::new();
    // Ones with nothing on them Hearth knows: looked at again only when something was written (a sleeping disk stays asleep).
    let mut blank: Vec<(String, u64)> = Vec::new();
    loop {
        // Somebody else signed in (or this PC's first person was just made): the drives are opened for them.
        let now = whose(Some(&me));
        if now.uid != me.uid || now.name != me.name {
            for d in &here {
                drives::detach(d);
            }
            here.clear();
            closed.clear();
            failed.clear();
            println!("[hearth-drives] the drives are {}'s now", now.name);
            me = now;
            file = Letters::file(&Path::new("/home").join(&me.name));
            media = Path::new("/run/media").join(&me.name);
            let (l, said) = Letters::load(&file);
            letters = l;
            if let Some(s) = said {
                println!("[hearth-drives] {s}");
            }
        }
        for l in keep::lock_others() {
            println!("[hearth-drives] {l}");
        }
        let busy = std::fs::read_to_string(drives::BUSY).unwrap_or_default();
        let found = drives::candidates(&skip);
        for d in drives::gone(&mut here, &found, &busy) {
            println!("[hearth-drives] {} ({}:) was taken out", if d.label.is_empty() { "a drive" } else { &d.label }, d.letter);
            drives::detach(&d);
        }
        // One that isn't open any more: closed, or formatted (then it's a new drive).
        let formatted = |d: &Drive| drives::read_start(&d.dev).as_deref().and_then(drives::probe).is_none_or(|f| f.id != d.id);
        closed.retain_mut(|(d, written)| {
            let now = drives::written(&d.dev);
            if !found.contains(&d.dev) || drives::is_open(&d.dev) || drives::busy(&busy, &d.dev) {
                return drives::busy(&busy, &d.dev) && found.contains(&d.dev);
            }
            std::mem::replace(written, now) == now || !formatted(d)
        });
        here.retain(|d| {
            if !found.contains(&d.dev) || drives::is_open(&d.dev) || drives::busy(&busy, &d.dev) || closed.iter().any(|(c, _)| c.dev == d.dev) {
                return true;
            }
            if formatted(d) {
                return false;
            }
            println!("[hearth-drives] {} ({}:) was closed", if d.label.is_empty() { "a drive" } else { &d.label }, d.letter);
            closed.push((d.clone(), drives::written(&d.dev)));
            true
        });
        // (one whose disk is being formatted is tried again after)
        blank.retain(|(d, _)| found.contains(d) && !drives::busy(&busy, d));
        failed.retain(|d| found.contains(d) && !drives::busy(&busy, d));
        let mut changed = false;
        for dev in &found {
            if here.iter().any(|d| &d.dev == dev) || failed.contains(dev) || drives::busy(&busy, dev) || drives::is_open(dev) {
                continue;
            }
            let written = drives::written(dev);
            if blank.contains(&(dev.clone(), written)) {
                continue;
            }
            blank.retain(|(d, _)| d != dev);
            let Some(f) = drives::read_start(dev).as_deref().and_then(drives::probe).filter(|_| !keep::not_for_people(dev)) else {
                blank.push((dev.clone(), written));
                continue;
            };
            let cat = drives::kind_of(dev);
            let name = if f.label.is_empty() { match cat { "sd" => "SD card", "usb" => "USB drive", "optical" => "CD/DVD", _ => "Drive" }.to_string() } else { f.label.clone() };
            let key = drives::letter_key(&f.id, dev, &here);
            let had = letters.letter_of(&key);
            let (letter, _) = letters.assign(&key, &name, "", cat);
            let Some(letter) = letter else {
                println!("[hearth-drives] {name}: every letter from D: to Y: is taken (change one in Files)");
                failed.push(dev.clone());
                continue;
            };
            match drives::attach(dev, &f, &key, letter, &media, me.uid, me.gid) {
                Ok(d) => {
                    let place = d.path.display().to_string();
                    changed |= letters.assign(&key, &name, &place, cat).1 || had.is_none();
                    println!("[hearth-drives] {name} ({letter}:) opened{}{}", match (d.read_only, d.why.as_str()) { (false, _) => String::new(), (_, "") => ", read-only".into(), (_, w) => format!(", read-only: {w}") }, if had.is_some() { ", the letter it had before" } else { "" });
                    // A handheld's own card is given to Steam once it runs, as SteamOS does.
                    if drives::for_steam(&d, drives::is_card(dev)) {
                        let part = dev.trim_start_matches("/dev/").to_string();
                        let at = d.path.display().to_string();
                        std::thread::spawn(move || {
                            let _ = std::process::Command::new("/bin/python3").args(["/usr/libexec/nimbus/hearth-game-card", "tell", &part, &at]).status();
                        });
                    }
                    here.push(d);
                }
                Err(e) => {
                    println!("[hearth-drives] {e}");
                    failed.push(dev.clone());
                }
            }
        }
        if changed {
            match letters.save(&file) {
                Ok(()) => {
                    // the person's own file
                    for p in [file.parent().unwrap_or(Path::new("/")).to_path_buf(), file.clone(), std::path::PathBuf::from(format!("{}.bak", file.display()))] {
                        if let Ok(c) = std::ffi::CString::new(p.to_string_lossy().as_bytes()) {
                            unsafe {
                                libc::chown(c.as_ptr(), me.uid, me.gid);
                            }
                        }
                    }
                }
                Err(e) => println!("[hearth-drives] the letters aren't kept this time: {e}"),
            }
        }
        let _ = std::fs::create_dir_all("/run/hearth");
        let list = drives::list_json(&here);
        if std::fs::read_to_string("/run/hearth/drives.json").ok().as_deref() != Some(list.as_str()) {
            let _ = std::fs::write("/run/hearth/.drives.json.tmp", &list);
            let _ = std::fs::rename("/run/hearth/.drives.json.tmp", "/run/hearth/drives.json");
        }
        if once {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
