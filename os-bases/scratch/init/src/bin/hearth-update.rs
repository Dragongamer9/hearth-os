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
//!   hearth-update menu                    the start menu shows at the next start
//!
//! LIST: `--from FOLDER` (catalog.json, catalog.json.sig and the files, on a USB stick), or `--list FILE` with
//! FILE.sig (a list the Store already has; the files are downloaded). Without one, the Store's list from hearthos.fun.

use std::path::{Path, PathBuf};

use hearth_init::layers;
use hearth_init::slots;
use hearth_init::update::{self, From, Offer};
use serde_json::json;

const LIST: &str = "https://hearthos.fun/store/catalog.json";

fn other(slot: &str) -> &'static str {
    if slot == "a" { "b" } else { "a" }
}

fn os() -> String {
    std::fs::read_to_string(update::OS).unwrap_or_default().trim().to_string()
}

/// The list, checked, and where its files are.
fn list(args: &mut Vec<String>) -> Result<(Vec<Offer>, From), String> {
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
    Ok((update::offers(&text, &sig, &key, &os())?, folder.map(From::Folder).unwrap_or(From::Web)))
}

fn ready(entry: &str, back: &str) {
    println!("[hearth-update] ready: restart to try it ({entry}). If it doesn't start, Hearth goes back to {back} by itself.");
}

fn install(mut args: Vec<String>) -> Result<(), String> {
    let _lock = update::lock()?;
    let (offers, from) = list(&mut args)?;
    if args.is_empty() {
        return Err("which part?".into());
    }
    let mut h = update::here()?;
    let base = h.newest();
    h.clean();
    let get = update::with_needs(&args, &offers, &h.versions(&base))?;
    for (i, o) in get.iter().enumerate() {
        update::stage("download", 90.0 * i as f64 / get.len() as f64, &format!("Getting {} {}", o.layer.name, o.layer.version));
        update::get(&h.system, o, &from)?;
        println!("[hearth-update] got and checked {} {} ({} MB)", o.layer.id, o.layer.version, o.layer.size >> 20);
    }
    update::stage("ready", 92.0, "Getting it ready for the next start");
    let new: Vec<_> = get.iter().map(|o| o.layer.clone()).collect();
    let title = new.iter().map(|l| format!("{} {}", l.name, l.version)).collect::<Vec<_>>().join(", ");
    let e = h.use_next(&base.slot, update::put(base.layers, &new), &title)?;
    update::stage("done", 100.0, "Restart to use it");
    println!("result: {}", json!({"entry": e, "restart": "pc", "parts": new.iter().map(|l| json!({"id": l.id, "version": l.version})).collect::<Vec<_>>()}));
    ready(&e, &h.state.good.clone());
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
    h.clean();
    let _ = std::fs::remove_file("/run/hearth/restart-needed");
    println!("[hearth-update] nothing is waiting for a restart any more");
    Ok(())
}

fn apply(system: &Path, kernel: &Path, ucode: Option<&Path>) -> Result<(), String> {
    let _lock = update::lock()?;
    let mut h = update::here()?;
    let next = other(&h.slot);
    let dir = h.esp.join(next);
    if !dir.join("cmdline").exists() {
        return Err(format!("slot {next} has no command line on the EFI partition: this disk wasn't made with two slots"));
    }
    let dev = slots::partition_named(&format!("HEARTH-SYSTEM-{}", next.to_uppercase())).ok_or(format!("can't find slot {next}'s partition"))?;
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
    let k = dir.join("linux.efi");
    let _ = std::fs::remove_file(&k);
    unsafe { libc::sync() };
    let size = update::write_system(system, &dev)?;
    println!("[hearth-update] wrote and checked {} MB", size >> 20);
    if let Some(u) = ucode {
        update::copy_checked(u, &dir.join("ucode.img"))?;
    }
    update::copy_checked(kernel, &k)?;
    // Store updates that are newer than what the new system comes with stay on top of it.
    let came = update::look_inside(system, |r| Ok(layers::built_in(r)))?;
    let keep: Vec<_> = now.layers.into_iter().filter(|l| came.get(&l.id).is_none_or(|v| layers::newer(&l.version, v))).collect();
    let e = h.use_next(next, keep, "A new Hearth system")?;
    ready(&e, &h.state.good.clone());
    Ok(())
}

fn status(as_json: bool) -> Result<(), String> {
    let h = update::here()?;
    let running = h.set(&h.entry);
    if as_json {
        let show = |e: &str| {
            let s = h.set(e);
            json!({"entry": e, "slot": s.slot, "title": s.title, "made": s.made, "parts": s.layers.iter().map(|l| json!({"id": l.id, "name": l.name, "version": l.version})).collect::<Vec<_>>()})
        };
        println!("{}", json!({"running": show(&h.entry), "main": show(&h.state.good), "before": h.state.before.as_deref().map(show), "waiting": h.state.trying.as_deref().map(show), "failed": h.state.failed, "versions": h.versions(&running)}));
    } else {
        println!("running {}{}; {}", if h.entry.len() == 1 { "slot " } else { "" }, h.entry, h.state.text().replace('\n', " ").trim());
        for l in &running.layers {
            println!("  {} {}", l.id, l.version);
        }
    }
    Ok(())
}

fn updates(mut args: Vec<String>) -> Result<(), String> {
    let (offers, _) = list(&mut args)?;
    let h = update::here()?;
    let have = h.versions(&h.newest());
    let v: Vec<_> = offers
        .iter()
        .map(|o| {
            let mine = have.get(&o.layer.id);
            json!({"id": o.layer.id, "name": o.layer.name, "version": o.layer.version, "size": o.layer.size, "notes": o.notes, "here": mine,
                "newer": mine.is_none_or(|m| layers::newer(&o.layer.version, m)), "restart": "pc"})
        })
        .collect();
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
        ["apply", system, kernel] => apply(Path::new(system), Path::new(kernel), None),
        ["apply", system, kernel, ucode] => apply(Path::new(system), Path::new(kernel), Some(Path::new(ucode))),
        _ => Err("hearth-update status | updates | install ID... | remove ID... | back | cancel | menu | apply SYSTEM.sqfs KERNEL.efi [UCODE.img]".into()),
    };
    if let Err(e) = r {
        println!("error: {e}");
        eprintln!("[hearth-update] {e}");
        std::process::exit(1);
    }
}
