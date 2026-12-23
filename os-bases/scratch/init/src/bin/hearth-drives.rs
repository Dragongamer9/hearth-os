//! hearth-drives: gives every drive you plug in its letter (D: to Y:, the same one every time) and opens it at
//! /run/media/<letter> (drives.rs: the Debian edition's rules and file). A service of hearth-init's; looks every
//! second, so a drive plugged in or taken out shows up at once.
//!
//!   hearth-drives          keeps watching
//!   hearth-drives once     looks once and ends (tests)

use std::path::Path;

use hearth_init::drives::{self, Drive, Letters};
use hearth_init::etc;

fn main() {
    let once = std::env::args().nth(1).as_deref() == Some("once");
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    // The test's update disk is read by hearth-update itself.
    let skip: Vec<String> = cmdline.split_whitespace().filter_map(|w| w.strip_prefix("hearth.test.update=")).map(str::to_string).collect();
    // The letters are kept with the first person of this PC (whose PC it is), in their AppData\Roaming\hearth.
    let me = etc::people(&std::fs::read_to_string("/etc/passwd").unwrap_or_default()).into_iter().next().unwrap_or(etc::Person { name: "hearth".into(), uid: 1000, gid: 1000 });
    let file = Letters::file(&Path::new("/home").join(&me.name));
    // Where Hearth Files looks for drives (its media folder: /run/media/<you>, as on the Debian edition).
    let media = Path::new("/run/media").join(&me.name);
    let media = media.as_path();
    let (mut letters, said) = Letters::load(&file);
    if let Some(s) = said {
        println!("[hearth-drives] {s}");
    }
    let mut here: Vec<Drive> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    loop {
        let found = drives::candidates(&skip);
        here.retain(|d| {
            if found.contains(&d.dev) {
                true
            } else {
                drives::detach(d);
                println!("[hearth-drives] {} ({}:) was taken out", if d.label.is_empty() { "a drive" } else { &d.label }, d.letter);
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
            let cat = drives::kind_of(dev);
            let name = if f.label.is_empty() { match cat { "sd" => "SD card", "usb" => "USB drive", "optical" => "CD/DVD", _ => "Drive" }.to_string() } else { f.label.clone() };
            let key = format!("uuid:{}", f.id);
            let had = letters.letter_of(&key);
            let (letter, _) = letters.assign(&key, &name, "", cat);
            let Some(letter) = letter else {
                println!("[hearth-drives] {name}: every letter from D: to Y: is taken (change one in Files)");
                failed.push(dev.clone());
                continue;
            };
            match drives::attach(dev, &f, letter, media) {
                Ok(d) => {
                    let place = d.path.display().to_string();
                    changed |= letters.assign(&key, &name, &place, cat).1 || had.is_none();
                    println!("[hearth-drives] {name} ({letter}:) opened{}{}", if d.read_only { ", read-only" } else { "" }, if had.is_some() { ", the letter it had before" } else { "" });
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
