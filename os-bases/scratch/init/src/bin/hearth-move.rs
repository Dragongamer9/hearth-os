//! hearth-move: a PC moves from Hearth OS on Debian to this Hearth, beside it, and back (src/moving.rs). Run as root.
//!
//!   hearth-move look [--read-all]   JSON: what's there and what a move would be. Changes nothing (on Debian too)
//!   hearth-move run                 {"disk", "id", "uuid"} from `look` on stdin, from the USB stick; "stage: {json}" lines, then
//!                                   "result: {json}" or "error: ..."
//!   hearth-move get DIR [--offer]   on Debian: Brackhorn from the Store's signed list into DIR (--offer: only says what there is; --from FOLDER: from there)
//!   hearth-move ready DIR           without a stick, on Debian: what was downloaded to DIR (start.efi and the system's pieces, {"files": [...]} on stdin) is
//!                                   made ready, and the next start (one) is the setup's
//!   hearth-move asked | unready     on Debian: is that asked for, and how did it go | all of it taken out again
//!   hearth-move step                in that one start: the move
//!   hearth-move undo                the same on stdin, from the stick or from Debian: all of it taken out again
//!   hearth-move keep | back         in the new Hearth: it starts first from now on | the one from before does again
//!   hearth-move clear [--for-good]  Hearth OS on Debian is taken off this PC, people's folders stay; without --for-good only whether it can be
//!   hearth-move sure                at each start here: the Hearth from before still has its line in the PC's own list
//!   hearth-move list                the PC's own start-up list, in words
//!   hearth-move changed             JSON: every file in people's folders that isn't what it was before the move
//!   hearth-move restore PERSON/FILE one of those as it was before; the newer one is kept beside it
//!   hearth-move finish [--state]    a home server's last steps after a move (src/finish.rs; a service runs it) | how far each is, as JSON
//!   hearth-move status              JSON: is there another Hearth beside this one, and which starts first now
//!
//! `run` and `undo` with --only take the one Hearth OS on Debian there is, instead of being told on stdin.

use hearth_init::moving;
use serde_json::Value;

fn told(args: &[String]) -> Result<Value, String> {
    if args.iter().any(|a| a == "--only") {
        return moving::only_one();
    }
    let mut t = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut t).map_err(|e| e.to_string())?;
    serde_json::from_str(&t).map_err(|_| "the plan can't be read".into())
}

/// Brackhorn for a PC without a stick: what the Store's signed list offers, or all of it into a folder.
fn get(args: &[String]) -> Result<Value, String> {
    use hearth_init::update::{self, From};
    let folder = args.iter().position(|a| a == "--from").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    let at = folder.clone().unwrap_or_else(|| "/run/hearth".into());
    let list = at.join("catalog.json");
    if folder.is_none() {
        std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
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
    let key = std::fs::read_to_string(update::KEY).ok().and_then(|t| update::read_key(&t)).ok_or("this PC has no key to check downloads with")?;
    let dir = args.get(1).filter(|d| !d.starts_with("--")).ok_or("into which folder?")?;
    moving::memory::get(std::path::Path::new(dir), &text, &sig, &key, &folder.map_or(From::Web, From::Folder), !args.iter().any(|a| a == "--offer"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let did = hearth_init::did::begin("move", &args, &["look", "status", "changed", "list", "sure", "asked"], &[]);
    let r = match args.first().map(String::as_str) {
        Some("look") => {
            println!("{}", moving::look(args.iter().any(|a| a == "--read-all")));
            Ok(())
        }
        Some("status") => {
            println!("{}", moving::status());
            Ok(())
        }
        Some("finish") if args.iter().any(|a| a == "--state") => {
            println!("{}", hearth_init::finish::state());
            Ok(())
        }
        Some("finish") => hearth_init::finish::run(),
        Some("changed") => moving::changed().map(|v| println!("{v}")),
        Some("run") => told(&args).and_then(|v| moving::run(&v)).map(|r| println!("result: {r}")),
        Some("get") => get(&args).map(|r| println!("result: {r}")),
        Some("ready") => told(&args).and_then(|v| moving::memory::ready(std::path::Path::new(args.get(1).map_or("", String::as_str)), &v)).map(|r| println!("result: {r}")),
        Some("unready") => moving::memory::unready().map(|r| println!("result: {r}")),
        Some("asked") => moving::memory::asked().map(|v| println!("{v}")),
        Some("step") => moving::memory::step().map(|r| println!("result: {r}")),
        Some("undo") => told(&args).and_then(|v| moving::undo(&v)).map(|r| println!("result: {r}")),
        Some("restore") => moving::restore(args.get(1).map_or("", String::as_str)).map(|r| println!("result: {r}")),
        Some("clear") => moving::clear(args.iter().any(|a| a == "--for-good")).map(|r| println!("result: {r}")),
        Some("sure") => moving::sure(),
        Some("list") => {
            println!("{}", moving::list());
            Ok(())
        }
        Some("keep") => moving::put_first(true).map(|r| println!("result: {r}")),
        Some("back") => moving::put_first(false).map(|r| println!("result: {r}")),
        _ => Err("hearth-move look [--read-all] | run | ready DIR | asked | unready | step | undo | keep | back | clear [--for-good] | status | changed | restore PERSON/FILE".into()),
    };
    did.end(&r);
    if let Err(e) = r {
        println!("error: {e}");
        std::process::exit(1);
    }
}
