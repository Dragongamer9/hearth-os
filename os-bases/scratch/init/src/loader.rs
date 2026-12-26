//! Updating hearth-boot, the program the PC's firmware starts (../state, LOADER; the other half is in boot/src/main.rs).
//!
//! The one the installer put where the firmware looks (`a`) is never written over. A newer one is put beside it
//! (`\hearth\boot\g1.efi`, its size and CRC in `g1.sum`), read back from the disk, and as the very last step `\hearth\loader` asks
//! for it to be tried at the next start. `a` starts it; hearth-init keeps it once Hearth is on the screen (`confirm`). Cut off
//! before the last step, nothing has changed; and whatever the newer one does, the next start has the one before.

use std::path::Path;

use hearth_bootstate::{loader_sum, LOADER, LOADER_WORD};

use crate::slots::{self, State};
use crate::update::{copy_checked, write_file};

type R<T> = Result<T, String>;

/// A start program bigger than this isn't one of Hearth's.
const MOST: usize = 8 << 20;

pub fn read(dir: &Path) -> State {
    slots::read_as(dir, LOADER).unwrap_or_else(|| State::new("a"))
}

/// The start program that started this Hearth: `hearth.loader=` on the start line.
pub fn running(cmdline: &str) -> String {
    cmdline.split_whitespace().find_map(|w| w.strip_prefix(LOADER_WORD)).filter(|n| slots::is_entry(n)).unwrap_or("a").to_string()
}

/// The version that came with one, when that's known.
pub fn version(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join("boot").join(format!("{name}.version"))).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// Whether these bytes are a hearth-boot that can be tried safely: a UEFI program for this kind of PC which knows about
/// being tried (it has the word in it that it's told its name with).
pub fn check(b: &[u8]) -> R<()> {
    let u16_at = |at: usize| b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    let pe = b.get(0x3c..0x40).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).filter(|p| *p < b.len());
    let right = b.len() <= MOST && b.starts_with(b"MZ") && pe.is_some_and(|p| b[p..].starts_with(b"PE\0\0") && u16_at(p + 4) == Some(0x8664) && u16_at(p + 24 + 68) == Some(10));
    if !right || !b.windows(LOADER_WORD.len()).any(|w| w == LOADER_WORD.as_bytes()) {
        return Err("this isn't a start program of Hearth's that can be tried safely. Nothing was changed".into());
    }
    Ok(())
}

/// Puts a newer start program beside the one that's used and has it tried at the next start. `dir`: `\hearth` on the EFI partition.
pub fn put(dir: &Path, file: &Path, version: Option<&str>) -> R<String> {
    let new = std::fs::read(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
    check(&new)?;
    let mut s = read(dir);
    // One that was waiting isn't tried any more; from here to the last step the one before is what starts.
    if s.trying.take().is_some() {
        s.tries = 0;
        write(dir, &s)?;
    }
    let boot = dir.join("boot");
    std::fs::create_dir_all(&boot).map_err(|e| format!("can't make {}: {e}", boot.display()))?;
    clean(dir, &s);
    let top = std::fs::read_dir(&boot).into_iter().flatten().flatten().filter_map(|e| number(&e.file_name().to_string_lossy())).chain([&s.good].into_iter().chain(&s.before).chain(&s.failed).filter_map(|n| number(n))).max().unwrap_or(0);
    let name = format!("g{}", top + 1);
    copy_checked(file, &boot.join(format!("{name}.efi")))?;
    write_file(&boot.join(format!("{name}.sum")), loader_sum(&new).as_bytes())?;
    if let Some(v) = version {
        write_file(&boot.join(format!("{name}.version")), format!("{v}\n").as_bytes())?;
    }
    ask(dir, &mut s, &name)?;
    Ok(name)
}

/// One that's waiting for its try isn't tried after all.
pub fn cancel(dir: &Path) -> R<()> {
    let mut s = read(dir);
    if s.trying.take().is_some() {
        s.tries = 0;
        write(dir, &s)?;
    }
    Ok(())
}

/// Has the one before it tried at the next start.
pub fn back(dir: &Path, cmdline: &str) -> R<String> {
    let mut s = read(dir);
    let now = running(cmdline);
    let to = s.before.clone().filter(|b| *b != now).or_else(|| (now != "a").then(|| "a".to_string())).ok_or("this is the start program the PC came with: there's none before it")?;
    ask(dir, &mut s, &to)?;
    Ok(to)
}

fn ask(dir: &Path, s: &mut State, name: &str) -> R<()> {
    if s.good == name {
        s.trying = None;
        s.tries = 0;
    } else {
        s.try_next(name);
    }
    write(dir, s)
}

fn write(dir: &Path, s: &State) -> R<()> {
    slots::write_as(dir, LOADER, s).map_err(|e| format!("can't write which start program is used: {e}"))
}

fn number(file: &str) -> Option<u64> {
    file.split('.').next()?.strip_prefix('g')?.parse().ok()
}

/// Takes away start programs nothing can go back to.
fn clean(dir: &Path, s: &State) {
    let keep = s.needed();
    for e in std::fs::read_dir(dir.join("boot")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let name = n.split('.').next().unwrap_or("").to_string();
        if slots::is_entry(&name) && name.len() > 1 && !keep.contains(&name) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Hearth is on the screen: the start program that got it there is kept. What there is to say about it.
pub fn confirm(dir: &Path, cmdline: &str) -> Vec<String> {
    let Some(mut s) = slots::read_as(dir, LOADER) else { return Vec::new() };
    let now = running(cmdline);
    let mut said = Vec::new();
    if s.trying.as_deref() == Some(&now) {
        said.push(format!("the newer start program {now} works: it's the one that's used now ({} is kept)", s.good));
    } else if let Some(f) = &s.failed {
        said.push(format!("LOADER-FELL-BACK: the start program {f} didn't work, so {now} is used"));
    }
    if s.started(&now) {
        if let Err(e) = write(dir, &s) {
            said.push(format!("{e} (it'll be tried again)"));
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(more: &str) -> Vec<u8> {
        let mut b = vec![0u8; 1024];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c] = 0x80;
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        b[0x80 + 24 + 68] = 10;
        b.extend(more.as_bytes());
        b
    }

    #[test]
    fn a_newer_start_program_is_tried_kept_and_cleaned_up_after() {
        let d = std::env::temp_dir().join(format!("hearth-loader-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("new.efi");
        std::fs::write(&f, program("hearth.loader= one")).unwrap();
        assert!(confirm(&d, "").is_empty(), "nothing to say on a PC that never had one");
        assert_eq!(put(&d, &f, Some("1")).unwrap(), "g1");
        assert_eq!(std::fs::read_to_string(d.join("boot/g1.sum")).unwrap(), loader_sum(&std::fs::read(&f).unwrap()));
        let mut s = read(&d);
        assert_eq!((s.good.as_str(), s.trying.as_deref(), s.tries), ("a", Some("g1"), 1));
        // hearth-boot counts the try, then Hearth comes up with it
        s.choose();
        write(&d, &s).unwrap();
        assert!(confirm(&d, "ro hearth.loader=g1")[0].contains("works"));
        assert_eq!((read(&d).good.as_str(), read(&d).before.as_deref(), version(&d, "g1").as_deref()), ("g1", Some("a"), Some("1")));
        // the next one doesn't work: back to g1, which is still there
        assert_eq!(put(&d, &f, None).unwrap(), "g2");
        let mut s = read(&d);
        s.choose();
        s.choose();
        write(&d, &s).unwrap();
        assert!(confirm(&d, "ro hearth.loader=g1")[0].contains("LOADER-FELL-BACK"));
        assert_eq!(put(&d, &f, None).unwrap(), "g3", "a name that failed isn't used again");
        assert!(d.join("boot/g1.efi").exists() && !d.join("boot/g2.efi").exists() && !d.join("boot/g2.sum").exists());
        assert_eq!(back(&d, "hearth.loader=g1").unwrap(), "a");
        assert_eq!(read(&d).trying.as_deref(), Some("a"));
        cancel(&d).unwrap();
        assert_eq!((read(&d).good.as_str(), read(&d).trying.clone(), read(&d).tries), ("g1", None, 0));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn only_a_start_program_that_knows_about_being_tried_goes_in() {
        assert!(check(&program("hearth.loader=")).is_ok());
        assert!(check(&program("")).is_err(), "one from before this could be tried");
        assert!(check(b"MZ hearth.loader=").is_err() && check(b"").is_err() && check(b"<html>").is_err());
        let mut arm = program("hearth.loader=");
        arm[0x84..0x86].copy_from_slice(&0xaa64u16.to_le_bytes());
        assert!(check(&arm).is_err());
        assert_eq!((running("ro hearth.loader=g4 x"), running("ro"), running("hearth.loader=../x")), ("g4".into(), "a".into(), "a".into()));
    }
}
