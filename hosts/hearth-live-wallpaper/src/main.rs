//! hearth-live-wallpaper: the commands Mantel and the app use. Every answer is one line of JSON.
use hearth_live_wallpaper::{daemon, library, paths, settings, still, worker};
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

const HELP: &str = "hearth-live-wallpaper: plays live wallpapers behind Hearth's desktop. Answers are JSON.
  list                                   the wallpapers on this PC
  play ID|FOLDER|FILE [--screen NAME]    on every screen, or on one
  stop [--screen NAME]                   back to the normal wallpaper
  turns SCREEN MINUTES [--shuffle] ID... a list that changes by itself (turns SCREEN off: no list)
  pause | resume
  set [--for ID] NAME=VALUE...           volume, sound, fps, scale, pause_in_games, pause_when_covered, pause_on_battery,
                                         quiet_for_others, web_online; for one wallpaper: volume, sound, scale, speed,
                                         network, mouse, colors. NAME= is the default again
  options ID [NAME=VALUE...|--reset]     a wallpaper's own options
  favorite ID on|off
  add FILE | remove ID                   your own videos and pictures in the list
  retry                                  try the wallpapers that stepped aside again
  state                                  what plays, how fast, what it costs, why it's paused
  hold WHY                               keeps them still until this command ends (locked, off, idle, game)
  restack                                puts them above Mantel's wallpaper again
  daemon | quit
  license                                what it's made of, and where to get the source";

fn connect(start: bool) -> Option<UnixStream> {
    let s = paths::runtime()?.join("socket");
    if let Ok(c) = UnixStream::connect(&s) { return Some(c); }
    if !start { return None; }
    Command::new(std::env::current_exe().ok()?).arg("daemon").stdin(Stdio::null()).stdout(Stdio::null()).process_group(0).spawn().ok()?;
    (0..200).find_map(|_| { std::thread::sleep(Duration::from_millis(50)); UnixStream::connect(&s).ok() })
}
fn ask(v: &Value, start: bool) -> Value {
    let Some(mut c) = connect(start) else {
        return if start { json!({"ok": false, "error": "The live wallpaper player couldn't start. It needs Hearth's desktop to be running."}) } else { json!({"ok": true, "running": false}) };
    };
    let _ = c.set_read_timeout(Some(Duration::from_secs(20)));
    let mut l = String::new();
    if writeln!(c, "{v}").and_then(|()| BufReader::new(c).read_line(&mut l)).is_ok() && let Ok(v) = serde_json::from_str(&l) { return v; }
    json!({"ok": false, "error": "The live wallpaper player didn't answer. Try again."})
}
/// NAME=VALUE: a number, true or false, or text. NAME= is null (the default again).
fn values(a: &[String]) -> Result<Map<String, Value>, String> {
    a.iter().map(|x| {
        let (k, v) = x.split_once('=').ok_or_else(|| format!("{x} isn't NAME=VALUE."))?;
        Ok((k.to_string(), if v.is_empty() { Value::Null } else { serde_json::from_str(v).ok().filter(|v: &Value| !v.is_array() && !v.is_object()).unwrap_or_else(|| json!(v)) }))
    }).collect()
}
fn flag(a: &mut Vec<String>, name: &str) -> Option<String> {
    let i = a.iter().position(|x| x == name)?;
    a.remove(i);
    (i < a.len()).then(|| a.remove(i))
}
/// A file named from the folder the command runs in; anything else as it is.
fn full(p: &str) -> String { std::path::Path::new(p).canonicalize().ok().filter(|_| p.contains(['/', '.'])).map(|p| p.display().to_string()).unwrap_or_else(|| p.into()) }

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let cmd = if a.is_empty() { "help".into() } else { a.remove(0) };
    let first = |a: &[String]| a.first().map(|p| full(p));
    let answer = match cmd.as_str() {
        "player" => std::process::exit(worker::run()),
        "still" => std::process::exit(still::run()),
        "daemon" => { if let Err(e) = daemon::run() { eprintln!("hearth-live-wallpaper: {e}"); std::process::exit(1); } return; }
        "list" => { let s = settings::Settings::load(paths::settings()); let mut l = library::Library::new(&paths::home()).list(&s.added()); l["favorites"] = json!(s.favorites()); l }
        "play" => { let s = flag(&mut a, "--screen"); ask(&json!({"do": "play", "id": first(&a), "screen": s}), true) }
        "stop" => { let s = flag(&mut a, "--screen"); ask(&json!({"do": "stop", "screen": s}), true) }
        "turns" if a.len() >= 2 => {
            let shuffle = a.iter().position(|x| x == "--shuffle").map(|i| a.remove(i)).is_some();
            if a[1] == "off" { ask(&json!({"do": "list", "screen": a[0], "items": null}), true) }
            else { ask(&json!({"do": "list", "screen": a[0], "minutes": a[1].parse::<u64>().unwrap_or(0), "shuffle": shuffle, "items": a[2..].iter().map(|x| full(x)).collect::<Vec<_>>()}), true) }
        }
        "pause" | "resume" => ask(&json!({"do": "pause", "on": cmd == "pause"}), false),
        "set" => { let i = flag(&mut a, "--for").map(|p| full(&p)); match values(&a) { Ok(v) => ask(&json!({"do": "set", "id": i, "values": v}), true), Err(e) => json!({"ok": false, "error": e}) } }
        "options" if a.len() == 1 => match library::Library::new(&paths::home()).find(&full(&a[0])) {
            Ok(i) => json!({"ok": true, "options": i.options, "chosen": settings::Settings::load(paths::settings()).options(&i.id), "preset": i.preset}),
            Err(e) => json!({"ok": false, "error": e}),
        },
        "options" if a.len() > 1 => {
            let i = full(&a.remove(0));
            if a[0] == "--reset" { ask(&json!({"do": "options", "id": i, "values": null}), true) } else { match values(&a) { Ok(v) => ask(&json!({"do": "options", "id": i, "values": v}), true), Err(e) => json!({"ok": false, "error": e}) } }
        }
        "favorite" if a.len() == 2 => ask(&json!({"do": "favorite", "id": first(&a), "on": a[1] == "on"}), true),
        "add" => ask(&json!({"do": "add", "path": first(&a)}), true),
        "remove" => ask(&json!({"do": "remove", "path": a.first()}), true),
        "retry" => ask(&json!({"do": "retry"}), true),
        "state" | "restack" | "quit" => ask(&json!({"do": cmd}), false),
        "hold" => loop {
            // The player can come and go meanwhile; this never starts it.
            if let Some(mut c) = connect(false) && writeln!(c, "{}", json!({"do": "hold", "why": a.first()})).is_ok() { let mut l = String::new(); let mut r = BufReader::new(c); while matches!(r.read_line(&mut l), Ok(n) if n > 0) { l.clear(); } }
            std::thread::sleep(Duration::from_secs(5));
        },
        "license" => { println!("{}", include_str!("../NOTICE")); return; }
        _ => { println!("{HELP}"); return; }
    };
    println!("{answer}");
    if answer["ok"] == json!(false) { std::process::exit(1); }
}
