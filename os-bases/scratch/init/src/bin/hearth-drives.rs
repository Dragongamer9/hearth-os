//! hearth-drives: gives every disk you plug in a drive letter (D:, E:...) and opens it at /run/media/<letter>
//! (drives.rs). A service of hearth-init's; looks every second (a disk plugged in or taken out shows up at once).
//!
//!   hearth-drives          keeps watching
//!   hearth-drives once     looks once, says what it opened, and ends (tests)

use std::path::Path;

use hearth_init::drives::{self, Drive, Letters};

fn main() {
    let once = std::env::args().nth(1).as_deref() == Some("once");
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    // The test's update disk is read by hearth-update itself.
    let skip: Vec<String> = cmdline.split_whitespace().filter_map(|w| w.strip_prefix("hearth.test.update=")).map(str::to_string).collect();
    let store = Path::new("/var/lib/hearth");
    let media = Path::new("/run/media");
    let mut letters = Letters::load(store);
    if letters.broken {
        println!("[hearth-drives] ProgramData\\Hearth\\drives.json couldn't be read: letters are given for now but not saved over it");
    }
    let mut here: Vec<Drive> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    loop {
        let found = drives::candidates(&skip);
        // gone: closed
        here.retain(|d| {
            if found.contains(&d.dev) {
                true
            } else {
                drives::detach(d);
                println!("[hearth-drives] {}: was taken out", d.letter);
                false
            }
        });
        failed.retain(|d| found.contains(d));
        let mut changed = false;
        for dev in &found {
            if here.iter().any(|d| &d.dev == dev) || failed.contains(dev) {
                continue;
            }
            let Some(f) = drives::read_start(dev).as_deref().and_then(drives::probe) else { continue };
            let in_use: Vec<char> = here.iter().map(|d| d.letter).collect();
            let Some((letter, new)) = letters.letter_for(&f.id, &in_use) else {
                println!("[hearth-drives] {dev}: every letter from D to Z is in use");
                failed.push(dev.clone());
                continue;
            };
            match drives::attach(dev, &f, letter, media) {
                Ok(d) => {
                    let name = if d.label.is_empty() { format!("{} drive", d.kind) } else { d.label.clone() };
                    println!("[hearth-drives] {name} ({letter}:) opened{}{}", if d.read_only { ", read-only" } else { "" }, if new { "" } else { ", the letter it had before" });
                    here.push(d);
                    changed |= new;
                }
                Err(e) => {
                    println!("[hearth-drives] {e}");
                    failed.push(dev.clone());
                }
            }
        }
        if changed {
            if let Err(e) = letters.save(store) {
                println!("[hearth-drives] the letters aren't kept: {e}");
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
