//! Which Hearth started, from the running system's side: once it has started properly, an update that was being tried
//! becomes the main one; a failed update is reported. The state is on the EFI partition (`\hearth\state`), shared with
//! hearth-boot (../state: how a power cut can't lose it).
//!
//! Hearth's partitions are looked up on **the disk this Hearth started from** first: with a Hearth USB stick in a PC
//! that has Hearth on it there are two of each name.

use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub use hearth_bootstate::{is_entry, State};

/// Where hearth-init writes down the disk Hearth started from ("sda"), before the updates go on top.
pub const DISK_NOTE: &str = "/run/hearth/disk";

/// The /sys folder of the partition `/` is on.
fn root_partition() -> Option<PathBuf> {
    let dev = std::fs::metadata("/").ok()?.dev();
    std::fs::canonicalize(format!("/sys/dev/block/{}:{}", libc::major(dev), libc::minor(dev))).ok()
}

/// The name of the disk this Hearth started from ("nvme0n1"), or None (a start-up image).
pub fn our_disk() -> Option<String> {
    if let Ok(d) = std::fs::read_to_string(DISK_NOTE) {
        return Some(d.trim().to_string()).filter(|d| !d.is_empty());
    }
    let p = root_partition()?;
    p.join("partition").exists().then(|| p.parent()?.file_name().map(|n| n.to_string_lossy().to_string()))?
}

/// The block device with this GPT partition name (from the kernel's /sys), on the disk Hearth started from; on
/// another disk only when Hearth didn't start from one.
pub fn partition_named(name: &str) -> Option<String> {
    let ours = our_disk();
    let mut other = None;
    let mut names: Vec<String> = std::fs::read_dir("/sys/class/block").ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    for n in names {
        let dir = Path::new("/sys/class/block").join(&n);
        let uevent = std::fs::read_to_string(dir.join("uevent")).unwrap_or_default();
        if !uevent.lines().any(|l| l.strip_prefix("PARTNAME=") == Some(name)) {
            continue;
        }
        let disk = std::fs::canonicalize(&dir).ok().and_then(|p| p.parent()?.file_name().map(|d| d.to_string_lossy().to_string()));
        match &ours {
            Some(o) if disk.as_ref() == Some(o) => return Some(format!("/dev/{n}")),
            Some(_) => {}
            None => {
                other.get_or_insert(format!("/dev/{n}"));
            }
        }
    }
    other
}

/// The entry that's running: hearth.entry= (hearth-boot adds it), or the slot itself.
pub fn running(cmdline: &str) -> Option<String> {
    let word = |k: &str| cmdline.split_whitespace().find_map(|w| w.strip_prefix(k)).filter(|v| is_entry(v)).map(str::to_string);
    word("hearth.entry=").or_else(|| word("hearth.slot="))
}

/// The files of the state that says which Hearth starts (hearth_bootstate::LOADER's say which start program).
const STATE: [&str; 2] = ["state", "state.bak"];

pub fn read(dir: &Path) -> Option<State> {
    read_as(dir, STATE)
}

pub fn read_as(dir: &Path, files: [&str; 2]) -> Option<State> {
    let one = |f: &str| std::fs::read(dir.join(f)).ok().and_then(|b| State::parse(&String::from_utf8_lossy(&b)));
    State::pick(one(files[0]), one(files[1]))
}

/// Writes both copies in place, the backup first, each on the disk before the next.
pub fn write(dir: &Path, s: &State) -> std::io::Result<()> {
    write_as(dir, STATE, s)
}

pub fn write_as(dir: &Path, files: [&str; 2], s: &State) -> std::io::Result<()> {
    // Everything the state may name is on the disk itself first, not only on its way there. (syncfs alone hands a FAT partition's
    // changes to the drive without telling it to keep them: the drive could then keep the state and lose the file it names. A folder's
    // fsync has the drive write out what it has. install/powercut.py tries every order.)
    let d = std::fs::File::open(dir)?;
    unsafe { libc::syncfs(std::os::fd::AsRawFd::as_raw_fd(&d)) };
    let _ = d.sync_all();
    let bytes = s.clone().sealed();
    for f in [files[1], files[0]] {
        let mut h = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(dir.join(f))?;
        h.seek(SeekFrom::Start(0))?;
        h.write_all(&bytes)?;
        h.set_len(bytes.len() as u64)?;
        h.sync_all()?;
    }
    Ok(())
}

/// What's said after starting: whether this was an update that's now kept, or one that failed.
pub fn started(state: &mut State, entry: &str) -> (bool, Vec<String>) {
    let mut said = Vec::new();
    let what = |e: &str| if e.len() == 1 { format!("slot {e}") } else { e.to_string() };
    if state.trying.as_deref() == Some(entry) {
        said.push(format!("the update in {} started fine: it's the main one now ({} is kept as the one to go back to)", what(entry), what(&state.good)));
    } else if let Some(f) = state.failed.clone() {
        said.push(format!("UPDATE-FELL-BACK: the update in {} didn't start, so Hearth went back to {}", what(&f), what(entry)));
    } else if state.good == entry {
        said.push(format!("running {} (the main one)", what(entry)));
    } else {
        said.push(format!("running {} (picked in the start menu; the main one is {})", what(entry), what(&state.good)));
    }
    (state.started(entry), said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tried_slot_that_starts_is_kept() {
        let mut s = State::parse("good=a\ntrying=b\ntries=0\n").unwrap();
        let (changed, said) = started(&mut s, "b");
        assert!(changed && s.good == "b" && s.trying.is_none(), "{said:?}");
        let mut s = State::parse("good=a\nfailed=b\n").unwrap();
        let (changed, said) = started(&mut s, "a");
        assert!(!changed && said[0].contains("UPDATE-FELL-BACK"));
        assert!(State::parse("garbage").is_none());
    }

    #[test]
    fn the_state_is_written_in_place_and_read_back() {
        let d = std::env::temp_dir().join(format!("hearth-slots-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("state"), "good=a\n").unwrap();
        let mut s = read(&d).unwrap();
        s.try_next("g7");
        write(&d, &s).unwrap();
        let ino = std::fs::metadata(d.join("state")).unwrap().ino();
        let s2 = read(&d).unwrap();
        assert_eq!((s2.trying.as_deref(), s2.tries), (Some("g7"), 1));
        write(&d, &s2).unwrap();
        assert_eq!(std::fs::metadata(d.join("state")).unwrap().ino(), ino);
        assert_eq!(std::fs::metadata(d.join("state")).unwrap().len(), 512);
        // the main one ruined: the backup counts
        std::fs::write(d.join("state"), "\0\0\0").unwrap();
        assert_eq!(read(&d).unwrap().trying.as_deref(), Some("g7"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_running_entry_comes_from_the_command_line() {
        assert_eq!(running("ro hearth.slot=a hearth.entry=g3").as_deref(), Some("g3"));
        assert_eq!(running("ro hearth.slot=b").as_deref(), Some("b"));
        assert_eq!(running("hearth.slot=../x"), None);
    }
}
