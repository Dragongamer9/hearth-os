//! hearth-update: changes the system this PC starts next, for the Hearth Store and Settings. Nothing that's running
//! is changed, every change gets one try at the next start and falls back by itself, and the PC is never restarted
//! by itself. How it works: src/update.rs.
//!
//!   hearth-update status [--json]         what's running, what's the main one, what's waiting for a restart
//!   hearth-update updates [LIST]          (JSON) the system parts in the Store's list, and which are newer
//!   hearth-update install ID... [LIST]    gets parts and has them tried at the next start
//!   hearth-update remove ID...            back to the copy the system came with, at the next start
//!   hearth-update back                    back to the Hearth before the last update, at the next start
//!   hearth-update cancel                  an update that's waiting for a restart isn't used after all
//!   hearth-update apply SYSTEM.sqfs KERNEL.efi [UCODE.img]   a whole new system, into the other slot
//!   hearth-update boot HEARTH-BOOT.efi    a newer start program (hearth-boot), tried at the next start (src/loader.rs)
//!   hearth-update boot back               back to the start program before it
//!   hearth-update menu                    the start menu shows at the next start
//!
//! Among the parts, `system` is a whole new system (into the other slot) and `hearth-boot` the start program.
//!
//! LIST: `--from FOLDER` (catalog.json, catalog.json.sig and the files, on a USB stick), or `--list FILE` with
//! FILE.sig (a list the Store already has; the files are downloaded). Without one, the Store's list from hearthos.fun.

use std::path::{Path, PathBuf};

use hearth_init::{btrfs, held};
use hearth_init::layers;
use hearth_init::loader;
use hearth_init::slots;
use hearth_init::update::{self, From, Offer, System, LOADER_ID, SYSTEM_ID};
use serde_json::{json, Value};

const LIST: &str = "https://hearthos.fun/store/catalog.json";

fn other(slot: &str) -> &'static str {
    if slot == "a" { "b" } else { "a" }
}

fn os() -> String {
    std::fs::read_to_string(update::OS).unwrap_or_default().trim().to_string()
}

/// What's in the Store's list for this Hearth OS, the list checked first.
struct List {
    parts: Vec<Offer>,
    system: Option<System>,
    from: From,
}

fn list(args: &mut Vec<String>) -> Result<List, String> {
    let mut take = |flag: &str| {
        let i = args.iter().position(|a| a == flag)?;
        args.remove(i);
        (i < args.len()).then(|| PathBuf::from(args.remove(i)))
    };
    let (folder, file) = (take("--from"), take("--list"));

    let path = match (&folder, file) {
        (Some(d), _) => d.join("catalog.json"),
        (None, Some(f)) => f,
        (None, None) => {
            let dir = Path::new("/run/hearth");
            for (from, to) in [(LIST.to_string(), "catalog.json"), (format!("{LIST}.sig"), "catalog.json.sig")] {
                let ok = std::process::Command::new("curl").args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--max-filesize", "4000000", "-o"]).arg(dir.join(to)).arg(&from).status().is_ok_and(|s| s.success());
                if !ok {
                    return Err("couldn't get the Hearth Store's list: check the internet connection and try again".into());
                }
            }
            dir.join("catalog.json")
        }
    };

    let text = std::fs::read(&path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    let sig = std::fs::read_to_string(format!("{}.sig", path.display())).map_err(|_| "the list of updates has no signature")?;
    let key = std::fs::read_to_string(update::KEY).ok().and_then(|t| update::read_key(&t)).ok_or("this Hearth has no key to check updates with")?;
    let v = update::read_list(&text, &sig, &key)?;
    Ok(List { parts: update::offers(&v, &os()), system: update::newest_system(&v, &os()), from: folder.map(From::Folder).unwrap_or(From::Web) })
}

/// Says how a download goes, a line for each percent.
fn telling(name: String, from: f64, to: f64, size: u64) -> impl FnMut(u64) {
    let mut told = -1i64;
    move |n| {
        let part = (n as f64 / size.max(1) as f64).min(1.0);
        if (part * 100.0) as i64 != told {
            told = (part * 100.0) as i64;
            update::stage("download", from + (to - from) * part, &format!("Getting {name}: {} of {} MB", n >> 20, (size >> 20).max(1)));
        }
    }
}

fn ready(entry: &str, back: &str) {
    println!("[hearth-update] ready: restart to try it ({entry}). If it doesn't start, Hearth goes back to {back} by itself.");
}

fn install(mut args: Vec<String>) -> Result<(), String> {
    let _lock = update::lock()?;
    let List { parts: offers, system, from } = list(&mut args)?;
    if args.is_empty() {
        return Err("which part?".into());
    }
    let mut h = update::here()?;
    h.clean();
    let whole = args.iter().any(|a| a == SYSTEM_ID);
    args.retain(|a| a != SYSTEM_ID);
    // What's needed is worked out before anything is got: a part that can't go in stops it all while nothing has changed yet.
    let get = if args.is_empty() { Vec::new() } else { update::with_needs(&args, &offers, &h.versions(&h.newest()))? };
    keep_downloads_of(&h.system, &get, system.as_ref().filter(|_| whole));
    let ends = if get.is_empty() { 80.0 } else { 60.0 };
    if whole {
        let s = system.ok_or("the Hearth Store has no whole system for this Hearth OS")?;
        get_system(&mut h, &s, &from, ends)?;
    }
    let begins = if whole { ends } else { 0.0 };
    for (i, o) in get.iter().enumerate() {
        let at = |i: usize| begins + (90.0 - begins) * i as f64 / get.len() as f64;
        update::stage("download", at(i), &format!("Getting {} {}", o.layer.name, o.layer.version));
        update::get(&h.system, o, &from, telling(o.layer.name.clone(), at(i), at(i + 1), o.layer.size))?;
        println!("[hearth-update] got and checked {} {} ({} MB)", o.layer.id, o.layer.version, o.layer.size >> 20);
    }
    update::stage("ready", 92.0, "Getting it ready for the next start");
    let (boot, new): (Vec<_>, Vec<_>) = get.iter().map(|o| o.layer.clone()).partition(|l| l.id == LOADER_ID);
    let mut e = h.state.trying.clone().unwrap_or(h.entry.clone());
    if !new.is_empty() {
        // on top of what's waiting for its restart, or of what's running
        let base = h.newest();
        let title = new.iter().map(|l| format!("{} {}", l.name, l.version)).collect::<Vec<_>>().join(", ");
        e = h.use_next(&base.slot, update::put(base.layers, &new), &title)?;
    }
    for l in &boot {
        let file = h.system.join("layers").join(&l.file);
        let n = update::look_inside(&file, |root| loader::put(&h.esp, &root.join("boot/hearth-boot.efi"), Some(&l.version)))?;
        println!("[hearth-update] the start program {n} is tried at the next start. If it doesn't work, the one before it is used by itself.");
        let _ = std::fs::write("/run/hearth/restart-needed", format!("{n}\n"));
        // it's on the EFI partition now
        let _ = std::fs::remove_file(&file);
    }
    update::stage("done", 100.0, "Restart to use it");
    println!("result: {}", json!({"entry": e, "restart": "pc", "parts": get.iter().map(|o| json!({"id": o.layer.id, "version": o.layer.version})).collect::<Vec<_>>()}));
    ready(&e, &h.state.good.clone());
    Ok(())
}

/// The folder a whole new system is downloaded into: one for each, so what's left of another one is never gone on with.
fn system_folder(system: &Path, s: &System) -> PathBuf {
    system.join("get").join(&s.files[0].sha256[..16])
}

/// Downloads that were cut off stay to go on with, but only those of what's being got now.
fn keep_downloads_of(system: &Path, get: &[Offer], whole: Option<&System>) {
    for e in std::fs::read_dir(system.join("layers")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.strip_prefix(".get-").is_some_and(|f| !get.iter().any(|o| o.layer.file == f)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let keep = whole.map(|s| system_folder(system, s));
    for e in std::fs::read_dir(system.join("get")).into_iter().flatten().flatten() {
        if Some(e.path()) != keep {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Gets a whole new system and puts it into the other slot. The download is kept until it's in.
fn get_system(h: &mut update::Here, s: &System, from: &From, ends: f64) -> Result<(), String> {
    let dir = system_folder(&h.system, s);
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let mut before = 0;
    for f in &s.files {
        let at = |n: u64| (ends - 20.0) * n as f64 / s.size() as f64;
        update::get_whole(&dir, f, from, &mut telling(format!("{} {}", s.name, s.version), at(before), at(before + f.size), f.size))?;
        before += f.size;
    }
    println!("[hearth-update] got and checked {} {} ({} MB)", s.name, s.version, s.size() >> 20);
    update::stage("copy", ends - 20.0, "Putting the new system beside this one");
    let at = |n: &str| Some(dir.join(n)).filter(|_| s.files.iter().any(|f| f.name == n));
    put_system(h, &dir.join("system.sqfs"), &dir.join("linux.efi"), at("ucode.img").as_deref(), Some(&s.version), &format!("{} {}", s.name, s.version))?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn remove(ids: &[String]) -> Result<(), String> {
    let _lock = update::lock()?;
    let mut h = update::here()?;
    let base = h.newest();
    h.clean();
    if let Some(i) = ids.iter().find(|i| !base.layers.iter().any(|l| l.id == **i)) {
        return Err(format!("\"{i}\" is the copy Hearth came with already"));
    }
    let left: Vec<_> = base.layers.into_iter().filter(|l| !ids.contains(&l.id)).collect();
    let e = h.use_next(&base.slot, left, &format!("Without {}", ids.join(", ")))?;
    println!("result: {}", json!({"entry": e, "restart": "pc"}));
    ready(&e, &h.state.good.clone());
    Ok(())
}

fn back() -> Result<(), String> {
    let _lock = update::lock()?;
    let mut h = update::here()?;
    let to = h.state.before.clone().filter(|b| *b != h.entry).ok_or("there's no Hearth before this one to go back to")?;
    h.ask(&to)?;
    println!("result: {}", json!({"entry": to, "restart": "pc"}));
    ready(&to, &h.state.good.clone());
    Ok(())
}

fn cancel() -> Result<(), String> {
    let _lock = update::lock()?;
    let mut h = update::here()?;
    h.ask_nothing()?;
    loader::cancel(&h.esp)?;
    h.clean();
    let _ = std::fs::remove_file("/run/hearth/restart-needed");
    println!("[hearth-update] nothing is waiting for a restart any more");
    Ok(())
}

fn apply(system: &Path, kernel: &Path, ucode: Option<&Path>) -> Result<(), String> {
    let _lock = update::lock()?;
    let mut h = update::here()?;
    let e = put_system(&mut h, system, kernel, ucode, None, "A new Hearth system")?;
    ready(&e, &h.state.good.clone());
    Ok(())
}

/// Writes a whole system into the other slot, and has it tried at the next start.
fn put_system(h: &mut update::Here, system: &Path, kernel: &Path, ucode: Option<&Path>, version: Option<&str>, title: &str) -> Result<String, String> {
    let next = other(&h.slot);
    let dir = h.esp.join(next);
    if !dir.join("cmdline").exists() {
        return Err(format!("slot {next} has no command line on the EFI partition: this disk wasn't made with two slots"));
    }
    let dev = slots::partition_named(&format!("HEARTH-SYSTEM-{}", next.to_uppercase())).ok_or(format!("can't find slot {next}'s partition"))?;
    // A system that can't open this PC's files never goes on it: it would start without them, and so would going back to it later.
    let kind = held::kind_at(&h.system).unwrap_or(held::Kind::Ext4);
    if !update::look_inside(system, |r| Ok(held::opens(r, kind)))? {
        return Err("that Hearth is from before Btrfs, and this PC's files are on Btrfs: it couldn't open them. Nothing was changed".into());
    }
    println!("[hearth-update] running slot {}; putting the new system into slot {next} ({dev})", h.slot);
    let now = h.newest();
    // Nothing on the slot being written over may be started while it's half written: no try, and nothing kept on it.
    h.ask_nothing()?;
    if h.set(&h.state.good).slot == next {
        return Err(format!("the main Hearth is on slot {next}: start the main one first"));
    }
    if h.state.before.clone().is_some_and(|b| h.set(&b).slot == next) {
        h.state.before = None;
        slots::write(&h.esp, &h.state).map_err(|e| e.to_string())?;
    }
    // Without its kernel hearth-boot never starts it. What belonged to the system before goes too: another processor fix or
    // number than this one's would be wrong.
    for f in ["linux.efi", "linux.sum", "ucode.img", "version"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    unsafe { libc::sync() };
    let size = update::write_system(system, &dev)?;
    println!("[hearth-update] wrote and checked {} MB", size >> 20);
    if let Some(u) = ucode {
        update::copy_checked(u, &dir.join("ucode.img"))?;
    }
    update::put_kernel(kernel, &dir)?;
    // Store updates that are newer than what the new system comes with stay on top of it.
    let came = update::look_inside(system, |r| Ok(layers::built_in(r)))?;
    let keep: Vec<_> = now.layers.into_iter().filter(|l| came.get(&l.id).is_none_or(|v| layers::newer(&l.version, v))).collect();
    if let Some(v) = version {
        update::write_file(&dir.join("version"), format!("{v}\n").as_bytes())?;
    }
    h.use_next(next, keep, title)
}

/// The start program: a newer one from a file, or back to the one before.
fn boot(what: &str) -> Result<(), String> {
    let _lock = update::lock()?;
    let h = update::here()?;
    let n = if what == "back" { loader::back(&h.esp, &cmdline())? } else { loader::put(&h.esp, Path::new(what), None)? };
    let _ = std::fs::write("/run/hearth/restart-needed", format!("{n}\n"));
    println!("[hearth-update] ready: restart to try the start program {n}. If it doesn't work, the one before it is used by itself.");
    Ok(())
}

/// The 2 GB a Btrfs is made smaller by, for when it's full (hearth-diskguard asks: on ext4 it has a file for that). How much is kept back now.
fn room(what: &str) -> Result<(), String> {
    let at = Path::new("/data");
    if held::kind_at(at) != Some(held::Kind::Btrfs) {
        return Err("this PC's files aren't on Btrfs: nothing is kept back this way".into());
    }
    let dev = slots::partition_named("HEARTH-DATA").ok_or("the partition with your files isn't there")?;
    let all = held::size(&dev).ok_or("the partition's size can't be read")?;
    match what {
        "use" => {
            btrfs::grow_when_full(at, &dev, all).map_err(|e| format!("the room kept aside couldn't be used: {e}"))?;
        }
        "keep" => {
            held::keep_back(at, &dev).map_err(|e| format!("no room could be set aside: {e}"))?;
        }
        _ => {}
    }
    let own = btrfs::room(at, &dev).map_err(|e| e.to_string())?.total;
    println!("{}", json!({"kept": all.saturating_sub(own)}));
    Ok(())
}

fn cmdline() -> String {
    std::fs::read_to_string("/proc/cmdline").unwrap_or_default()
}

fn status(as_json: bool) -> Result<(), String> {
    let h = update::here()?;
    let running = h.set(&h.entry);
    if as_json {
        let show = |e: &str| {
            let s = h.set(e);
            json!({"entry": e, "slot": s.slot, "title": s.title, "made": s.made, "parts": s.layers.iter().map(|l| json!({"id": l.id, "name": l.name, "version": l.version})).collect::<Vec<_>>()})
        };
        println!("{}", json!({"running": show(&h.entry), "main": show(&h.state.good), "before": h.state.before.as_deref().map(show), "waiting": h.state.trying.as_deref().map(show), "failed": h.state.failed, "versions": h.versions(&running),
            "startProgram": start_program(&h.esp)}));
    } else {
        println!("running {}{}; {}", if h.entry.len() == 1 { "slot " } else { "" }, h.entry, h.state.text().replace('\n', " ").trim());
        for l in &running.layers {
            println!("  {} {}", l.id, l.version);
        }
        let p = start_program(&h.esp);
        println!("  start program {}{}", p["running"].as_str().unwrap_or("a"), p["waiting"].as_str().map(|w| format!(" ({w} is tried at the next start)")).unwrap_or_default());
    }
    Ok(())
}

fn start_program(esp: &Path) -> Value {
    let l = loader::read(esp);
    let now = loader::running(&cmdline());
    json!({"version": loader::version(esp, &now), "running": now, "main": l.good, "before": l.before, "waiting": l.trying, "failed": l.failed})
}

fn updates(mut args: Vec<String>) -> Result<(), String> {
    let List { parts: offers, system, .. } = list(&mut args)?;
    let h = update::here()?;
    let have = h.versions(&h.newest());
    let mut v: Vec<_> = offers
        .iter()
        .map(|o| {
            let mine = have.get(&o.layer.id);
            json!({"id": o.layer.id, "name": o.layer.name, "version": o.layer.version, "size": o.layer.size, "notes": o.notes, "here": mine,
                "newer": mine.is_none_or(|m| layers::newer(&o.layer.version, m)), "restart": "pc"})
        })
        .collect();
    // One that came without a number (made from a USB stick that didn't have one) counts as older than any with one.
    if let Some(s) = system {
        let mine = have.get(SYSTEM_ID);
        v.insert(0, json!({"id": SYSTEM_ID, "name": s.name, "version": s.version, "size": s.size(), "notes": s.notes, "here": mine,
            "newer": mine.is_none_or(|m| layers::newer(&s.version, m)), "restart": "pc"}));
    }
    println!("{}", json!(v));
    Ok(())
}

fn menu() -> Result<(), String> {
    let mut h = update::here()?;
    h.state.menu = true;
    slots::write(&h.esp, &h.state).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default().to_vec();
    let r = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["status"] => status(false),
        ["status", "--json"] => status(true),
        ["updates", ..] => updates(rest),
        ["install", ..] => install(rest),
        ["remove", _, ..] => remove(&rest),
        ["back"] => back(),
        ["cancel"] => cancel(),
        ["menu"] => menu(),
        ["boot", what] => boot(what),
        ["room"] => room(""),
        ["room", what @ ("use" | "keep")] => room(what),
        ["apply", system, kernel] => apply(Path::new(system), Path::new(kernel), None),
        ["apply", system, kernel, ucode] => apply(Path::new(system), Path::new(kernel), Some(Path::new(ucode))),
        _ => Err("hearth-update status | updates | install ID... | remove ID... | back | cancel | menu | boot FILE|back | room [use|keep] | apply SYSTEM.sqfs KERNEL.efi [UCODE.img]".into()),
    };
    if let Err(e) = r {
        println!("error: {e}");
        eprintln!("[hearth-update] {e}");
        std::process::exit(1);
    }
}
