//! Hearth OS on Debian becomes Brackhorn without a USB stick (../../../step, ../../../MOVE-FROM-DEBIAN.md "Without a stick"):
//!
//!   ready    on Debian: the download is there and whole. The start-up file goes on Debian's own start-up partition, with a note of where the system
//!            is, and the PC is asked to start it **once** (BootNext). Its list keeps Debian first, and no other line is touched.
//!   step     in the start that follows, which runs wholly from memory: the move itself (`run`), and how it went, for Debian to show.
//!   unready  on Debian: all of that taken out again. How it went is kept until it's been read.
//!
//! Whatever happens in between, the next start is Debian's: the one start was used up.

use std::os::unix::fs::MetadataExt;

use super::*;

/// On Debian's start-up partition (step/src/main.rs looks there too).
const PLACE: &str = "EFI/brackhorn-setup";
const TITLE: &str = "Brackhorn setup";
const PLAN: &str = "plan.json";
const RESULT: &str = "result.json";
const START: &str = "start.efi";
/// What the start from memory was told, on the start-up partition of the stick it made.
const TOLD: &str = "/boot/efi/hearth/step.json";
/// What the setup needs besides its own system in memory, in bytes.
const MEMORY: u64 = 1800 << 20;

/// Is this the start that runs from memory?
pub fn here(cmdline: &str) -> bool {
    cmdline.split_whitespace().any(|w| w == "hearth.step=1")
}

/// Does a line of the PC's list start the setup?
pub(super) fn is_setup(option: &[u8]) -> bool {
    let name: Vec<u8> = "\\brackhorn-setup\\".encode_utf16().flat_map(u16::to_le_bytes).collect();
    option.windows(name.len()).any(|w| w.eq_ignore_ascii_case(&name))
}

fn forget_setup() {
    let ours: Vec<u16> = install::entries().into_iter().filter(|n| install::firmware_get(&format!("Boot{n:04X}")).is_some_and(|b| is_setup(&b))).collect();
    if ours.is_empty() {
        return;
    }
    if install::firmware_get("BootNext").is_some_and(|b| install::numbers(&b).iter().any(|n| ours.contains(n))) {
        install::firmware_forget("BootNext");
    }
    // (a firmware that put it in the order by itself)
    let order = install::boot_order();
    if order.iter().any(|n| ours.contains(n)) {
        let _ = install::set_boot_order(&order.into_iter().filter(|n| !ours.contains(n)).collect::<Vec<_>>());
    }
    ours.iter().for_each(|n| install::firmware_forget(&format!("Boot{n:04X}")));
}

/// Debian's start-up partition.
fn their_esp(o: &Old) -> R<Part> {
    o.table.parts().into_iter().find(|p| p.kind == gpt::ESP && !p.name.starts_with("HEARTH-")).ok_or("the start-up partition of Hearth OS can't be found".into())
}

/// It, opened for writing for as long as this is kept (in a place of its own, also when Debian has it open).
fn esp(o: &Old) -> R<Open> {
    let at = PathBuf::from("/run/hearth/setup-esp");
    std::fs::create_dir_all(&at).map_err(e2s)?;
    mount(&gpt::part_dev(&format!("/dev/{}", o.disk), their_esp(o)?.number), &at.to_string_lossy(), "vfat", 0, "umask=0077").map_err(|e| format!("its start-up partition doesn't open ({e})"))?;
    Ok(Open(at, true))
}

/// Written whole or not at all, and on the drive when this returns.
fn note(dir: &Path, name: &str, v: &Value) -> R<()> {
    let new = dir.join(format!("{name}.new"));
    crate::update::write_file(&new, v.to_string().as_bytes())?;
    std::fs::rename(&new, dir.join(name)).map_err(e2s)?;
    File::open(dir).and_then(|d| d.sync_all()).map_err(e2s)
}

/// The Hearth OS this runs on.
pub(super) fn own() -> R<Old> {
    if slots::our_disk().is_some_and(|_| Path::new("/boot/efi/hearth").is_dir()) {
        return Err("this PC runs Brackhorn already".into());
    }
    let mut v: Vec<Old> = olds().into_iter().filter(|o| opened(&o.dev).is_some()).collect();
    match v.len() {
        1 => Ok(v.remove(0)),
        0 => Err("this isn't Hearth OS, or it isn't on a drive of this PC".into()),
        _ => Err("there's more than one Hearth OS open".into()),
    }
}

/// The newest Brackhorn in the Store's list that can be set up without a stick: its system and its start.
pub fn offered(list: &Value) -> Option<(crate::update::System, crate::update::Whole)> {
    let all = list["systems"].as_array().into_iter().flatten().filter_map(|v| {
        let s = crate::update::System::from_json(v)?;
        Some((crate::update::System::whole(&v["files"][START], START)?, s))
    });
    all.reduce(|a, b| if crate::layers::newer(&b.1.version, &a.1.version) { b } else { a }).map(|(start, s)| (s, start))
}

/// The Store's list, its signature and the key to check it with. `folder`: from there (catalog.json and catalog.json.sig), not the web.
pub fn list(folder: Option<&Path>) -> R<(Vec<u8>, String, [u8; 32])> {
    let at = folder.unwrap_or(Path::new("/run/hearth"));
    let list = at.join("catalog.json");
    if folder.is_none() {
        std::fs::create_dir_all(at).map_err(e2s)?;
        for end in ["", ".sig"] {
            let (url, to) = (format!("https://hearthos.fun/store/catalog.json{end}"), format!("{}{end}", list.display()));
            let ok = std::process::Command::new("curl").args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--max-filesize", "4000000", "-o", &to, &url]).status().is_ok_and(|s| s.success());
            if !ok {
                return Err("the Store's list couldn't be got: check the internet connection and try again".into());
            }
        }
    }
    let text = std::fs::read(&list).map_err(|e| format!("the Store's list can't be read: {e}"))?;
    let sig = std::fs::read_to_string(format!("{}.sig", list.display())).map_err(|_| "the Store's list has no signature")?;
    let key = std::fs::read_to_string(crate::update::KEY).ok().and_then(|t| crate::update::read_key(&t)).ok_or("this PC has no key to check downloads with")?;
    Ok((text, sig, key))
}

/// Gets it into `dir`, going on from what's there. The list is looked at first: only what Brackhorn's own key signed is ever got. `{"offer": ...}` is said without `go`.
pub fn get(dir: &Path, text: &[u8], sig: &str, key: &[u8; 32], from: &crate::update::From, go: bool) -> R<Value> {
    let list = crate::update::read_list(text, sig, key)?;
    let Some((s, start)) = offered(&list) else { return Ok(json!({"offer": null})) };
    let sys = s.files.iter().find(|f| f.name == "system.sqfs").ok_or("the list has no system in it")?;
    let all = sys.size + start.size;
    let said = json!({"offer": {"version": s.version, "notes": s.notes, "size": all}, "files": ["system.sqfs"]});
    if !go {
        return Ok(said);
    }
    get_telling(dir, text, sig, key, from, &mut |n, all| stage("download", n as f64 * 100.0 / all as f64, "Downloading Brackhorn"))
}

/// All of it; `tell` hears how many bytes of how many are there.
pub fn get_telling(dir: &Path, text: &[u8], sig: &str, key: &[u8; 32], from: &crate::update::From, tell: &mut dyn FnMut(u64, u64)) -> R<Value> {
    let said = get(dir, text, sig, key, from, false)?;
    let Some((s, start)) = offered(&crate::update::read_list(text, sig, key)?) else { return Ok(said) };
    let sys = s.files.iter().find(|f| f.name == "system.sqfs").ok_or("the list has no system in it")?;
    let all = sys.size + start.size;
    std::fs::create_dir_all(dir).map_err(e2s)?;
    // (what's left of another version's isn't gone on with)
    let of = dir.join("of");
    if std::fs::read_to_string(&of).ok().as_deref() != Some(&start.sha256) {
        for e in std::fs::read_dir(dir).map_err(e2s)?.flatten().filter(|e| ["system.sqfs", START].iter().any(|n| e.file_name().to_string_lossy().starts_with(n))) {
            let _ = std::fs::remove_file(e.path());
        }
        std::fs::write(&of, &start.sha256).map_err(e2s)?;
    }
    let mut before = 0;
    for w in [&start, sys] {
        crate::update::get_whole(dir, w, from, &mut |n| tell(before + n, all))?;
        before += w.size;
    }
    Ok(said)
}

/// The PC's memory, in bytes.
fn memory() -> u64 {
    std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok())).unwrap_or(0) << 10
}

/// Why this PC can't do it without a stick (besides what `look` says).
pub fn not_from_memory(system: u64) -> Option<String> {
    let (have, need) = (memory(), system + MEMORY);
    (have < need).then(|| format!("This PC has {:.1} GB of memory and this way needs {:.1} GB. From a USB stick it works with less.", have as f64 / 1e9, need as f64 / 1e9))
}

/// `dir` (on the drive Hearth OS is on) holds the download: start.efi, and the system's pieces, in order, named in `v["files"]`. Their numbers were
/// checked by whoever got them; the start looks at the system's again. `v["kargs"]`: for the installed Brackhorn's start line (tests).
pub fn ready(dir: &Path, v: &Value) -> R<Value> {
    let o = own()?;
    let (seen, _) = look_at(&o, false);
    if seen["state"] == "beside" {
        return Err("Brackhorn is beside this one already".into());
    }
    if let Some(s) = seen["stops"].as_array().and_then(|s| s.iter().find_map(Value::as_str)) {
        return Err(s.trim_end_matches('.').into());
    }
    let names: Vec<String> = v["files"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let (mut files, mut size) = (Vec::new(), 0);
    {
        // Where they are as seen from the top of the file system: the start opens that, not Debian's folders.
        let top = Open::top(&o.dev, false)?;
        let within = var_of(&top.0);
        for n in &names {
            let f = dir.join(n);
            let m = std::fs::metadata(&f).map_err(|e| format!("{n} isn't there ({e})"))?;
            let under = dir.strip_prefix("/var").map_err(|_| "the download has to be in /var")?.join(n);
            let there = within.join(under);
            if std::fs::metadata(&there).map(|t| (t.ino(), t.len())).ok() != Some((m.ino(), m.len())) {
                return Err(format!("{n} isn't on the drive Hearth OS is on"));
            }
            size += m.len();
            files.push(there.strip_prefix(&top.0).map_err(e2s)?.to_string_lossy().into_owned());
        }
        // (the start doesn't play anything back: what isn't on the drive yet wouldn't be there for it)
        for n in &names {
            File::open(dir.join(n)).and_then(|f| f.sync_all()).map_err(|e| format!("{n} can't be written to the drive ({e})"))?;
        }
        done(&top.0)?;
    }
    if files.is_empty() {
        return Err("the download isn't there".into());
    }
    if let Some(why) = not_from_memory(size) {
        return Err(why.trim_end_matches('.').into());
    }
    let part = their_esp(&o)?;
    let id = gpt::guid(&part.id).ok_or("its number can't be read")?;
    let at = esp(&o)?;
    let place = at.0.join(PLACE);
    std::fs::create_dir_all(&place).map_err(|e| format!("the start-up partition can't be written to ({e})"))?;
    for f in [RESULT, PLAN, START] {
        let _ = std::fs::remove_file(place.join(f));
    }
    let start = dir.join(START);
    let need = std::fs::metadata(&start).map_err(|e| format!("its start isn't there ({e})"))?.len();
    if crate::layout::free_bytes(&place.to_string_lossy()).is_some_and(|f| f < need + (8 << 20)) {
        return Err(format!("the start-up partition is full: {} MB more has to be free on it", (need >> 20) + 8));
    }
    let r = (|| {
        crate::update::copy_checked(&start, &place.join(START))?;
        note(&place, PLAN, &json!({"uuid": o.sup.uuid, "files": files, "kargs": v["kargs"]}))?;
        drop(at);
        install::firmware_open()?;
        // Before anything else may start even once: Debian has a line that's its own, and lasts.
        make_sure_of(&o).map_err(|e| format!("Hearth OS's own line in the PC's start-up list couldn't be made sure of: {e}"))?;
        forget_setup();
        let n = install::add_option(TITLE, &part, &id, &format!("\\{}\\{START}", PLACE.replace('/', "\\")))?;
        install::firmware_set("BootNext", &n.to_le_bytes())?;
        if install::firmware_get("BootNext").map(|b| install::numbers(&b)) != Some(vec![n]) {
            return Err("this PC doesn't keep what it's asked to start next: use a USB stick".into());
        }
        Ok(())
    })();
    if let Err(e) = r {
        let _ = unready();
        return Err(e);
    }
    Ok(json!({"ready": true, "size": size}))
}

/// The start-up file, the note and the line in the PC's list are taken out. What was said about how it went is given back, and gone after.
pub fn unready() -> R<Value> {
    let o = own()?;
    install::firmware_open()?;
    forget_setup();
    let at = esp(&o)?;
    let place = at.0.join(PLACE);
    let said: Value = std::fs::read(place.join(RESULT)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    if place.exists() {
        std::fs::remove_dir_all(&place).map_err(|e| format!("the start-up partition can't be written to ({e})"))?;
        let _ = File::open(at.0.join("EFI")).and_then(|d| d.sync_all());
    }
    Ok(json!({"ready": false, "result": said}))
}

/// Is it asked for, and what was said the last time. Changes nothing.
pub fn asked() -> R<Value> {
    let o = own()?;
    let at = esp(&o)?;
    let place = at.0.join(PLACE);
    let said: Value = std::fs::read(place.join(RESULT)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let next = install::firmware_get("BootNext").and_then(|b| install::numbers(&b).first().copied()).and_then(|n| install::firmware_get(&format!("Boot{n:04X}"))).is_some_and(|b| is_setup(&b));
    // (started and never said how it went: the power went, or it stopped answering)
    Ok(json!({"ready": next && place.join(PLAN).exists(), "stopped": !next && said.is_null() && place.join(PLAN).exists(), "result": said, "state": Open::top(&o.dev, false).map(|t| how_far(&o, &t.0)).unwrap_or("")}))
}

/// Brackhorn is beside this one already: the next start is its, once.
pub fn once() -> R<Value> {
    let o = own()?;
    if Open::top(&o.dev, false).map(|t| how_far(&o, &t.0))? != "beside" {
        return Err("Brackhorn isn't on this PC".into());
    }
    let r = once_more(&o)?;
    if r["entry"] == true { Ok(r) } else { Err("this PC's start-up list can't be changed".into()) }
}

/// Did Brackhorn get as far as the screen, in any of its last starts? It writes that down with its own log. None: it can't be told.
pub fn came_up() -> Option<bool> {
    let o = own().ok()?;
    let p = o.table.parts().into_iter().find(|p| p.name == "HEARTH-DATA")?;
    let at = PathBuf::from("/run/hearth/setup-data");
    std::fs::create_dir_all(&at).ok()?;
    mount(&gpt::part_dev(&format!("/dev/{}", o.disk), p.number), &at.to_string_lossy(), "ext4", libc::MS_RDONLY, keep::leave_alone("ext4")).ok()?;
    let at = Open(at, true);
    Some(std::fs::read_dir(at.0.join("system/log")).into_iter().flatten().flatten().any(|d| d.path().join("up").exists()))
}

/// The move, in the start from memory.
pub fn step() -> R<Value> {
    if !here(&std::fs::read_to_string("/proc/cmdline").unwrap_or_default()) {
        return Err("this isn't the start that moves a PC without a USB stick".into());
    }
    let plan: Value = std::fs::read(TOLD).map_err(e2s).and_then(|b| serde_json::from_slice(&b).map_err(e2s)).map_err(|e| format!("what this start was told can't be read: {e}"))?;
    let o = olds().into_iter().find(|o| plan["uuid"] == o.sup.uuid.as_str()).ok_or("the Hearth OS this was started from can't be found")?;
    let _ = install::firmware_open().map(|()| forget_setup());
    let r = run(&json!({"disk": format!("/dev/{}", o.disk), "id": install::id_of(&o.disk), "uuid": o.sup.uuid, "kargs": plan["kargs"]}));
    let said = match &r {
        Ok(_) => json!({"ok": true}),
        Err(e) => json!({"ok": false, "at": "move", "why": e}),
    };
    if let Err(e) = leave(&o, &said) {
        println!("log: how it went couldn't be written down for Hearth OS: {e}");
    }
    r
}

/// How it went, and nothing of the setup left to start.
fn leave(o: &Old, said: &Value) -> R<()> {
    let _ = std::fs::write(install::BUSY, &o.disk);
    let r = keep::Unlocked::new(&o.disk).map_err(e2s).and_then(|_open| {
        let at = esp(o)?;
        let place = at.0.join(PLACE);
        std::fs::create_dir_all(&place).map_err(e2s)?;
        note(&place, RESULT, said)?;
        for f in [START, PLAN] {
            let _ = std::fs::remove_file(place.join(f));
        }
        drop(at);
        unsafe { libc::sync() };
        Ok(())
    });
    let _ = std::fs::remove_file(install::BUSY);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setups_line_is_told_from_debians() {
        let p = Part { number: 1, kind: gpt::ESP.into(), id: String::new(), first: 2048, last: 4095, name: "EFI System".into() };
        let line = |f: &str| install::load_option("x", &p, &[1; 16], 512, f);
        assert!(is_setup(&line("\\EFI\\brackhorn-setup\\start.efi")));
        assert!(!is_setup(&line("\\EFI\\debian\\shimx64.efi")));
        assert!(!is_setup(&line("\\EFI\\Hearth\\hearth-boot.efi")));
    }

    #[test]
    fn the_newest_that_can_start_from_memory_is_offered_and_got_whole() {
        let d = std::env::temp_dir().join(format!("hearth-get-{}", std::process::id()));
        let (here, to) = (d.join("here"), d.join("to"));
        std::fs::create_dir_all(&here).unwrap();
        let file = |n: &str, t: &str| {
            std::fs::write(here.join(n), t).unwrap();
            let sum = crate::layers::sha256_of(&here.join(n)).unwrap();
            json!({"size": t.len(), "sha256": sum, "pieces": [{"url": format!("https://example.invalid/{n}"), "size": t.len(), "sha256": sum}]})
        };
        let (sys, k, start) = (file("s", "the system"), file("k", "the kernel"), file("e", "the start"));
        let one = |v: &str, start: Value| json!({"version": v, "os": "scratch", "files": {"system.sqfs": sys, "linux.efi": k, "start.efi": start}});
        let list = json!({"systems": [one("1.0.3", start.clone()), one("1.0.10", start), one("1.0.11", Value::Null)]});
        assert_eq!(offered(&list).unwrap().0.version, "1.0.10", "never one that can't be started this way");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
        let text = list.to_string();
        let sig: String = ed25519_dalek::Signer::sign(&key, text.as_bytes()).to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let (public, from) = (key.verifying_key().to_bytes(), crate::update::From::Folder(here.clone()));
        assert_eq!(get(&to, text.as_bytes(), &sig, &public, &from, false).unwrap()["offer"]["version"], "1.0.10");
        assert!(!to.exists(), "only asked");
        get(&to, text.as_bytes(), &sig, &public, &from, true).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("start.efi")).unwrap(), "the start");
        assert_eq!(std::fs::read_to_string(to.join("system.sqfs")).unwrap(), "the system");
        assert!(get(&to, b"{}", &sig, &public, &from, true).is_err(), "a list somebody changed");
        std::fs::write(here.join("s"), "changed!!!").unwrap();
        std::fs::remove_dir_all(&to).unwrap();
        assert!(get(&to, text.as_bytes(), &sig, &public, &from, true).is_err(), "a file somebody changed");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_the_start_that_says_so_is_it() {
        assert!(here("quiet hearth.stick=1 hearth.step=1"));
        assert!(!here("quiet hearth.stick=1 hearth.step=10"));
    }

    #[test]
    fn a_note_is_there_whole() {
        let d = std::env::temp_dir().join(format!("hearth-note-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        note(&d, "a.json", &json!({"ok": true})).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("a.json")).unwrap(), r#"{"ok":true}"#);
        assert!(!d.join("a.json.new").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
