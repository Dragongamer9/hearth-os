//! `orca [--replace] | --quit`: the screen reader. Says what has the keyboard, what's typed, where the text cursor goes, which window
//! came up and what programs ask to have said, through the accessibility bus every toolkit talks to (Qt, so Mantel and Settings' pages;
//! GTK, web pages and the browser). The voice is espeak-ng, played by PipeWire. It answers to Orca's name because Settings and the
//! shortcut (Super+Alt+S) call that; it's Hearth's own, and small: no braille, no web page by headings yet.
//! Nothing of it runs while it's off.

use crate::{names, read, R};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedValue, Value};

// ------------------------------------------------------------------ the voice

/// The voice for a language ("es_MX.UTF-8" -> es-419 isn't one espeak always has, so the language alone is enough).
fn voice(lang: &str) -> String {
    let l = lang.split(['.', '@']).next().unwrap_or("").to_ascii_lowercase().replace('_', "-");
    match l.as_str() {
        "" | "c" | "posix" => "en-us".into(),
        "en-us" | "en-gb" | "pt-br" => l,
        _ => match l.split('-').next().unwrap_or("en") {
            "en" => "en-us".into(),
            "zh" => "cmn".into(),
            "no" => "nb".into(),
            x => x.into(),
        },
    }
}

/// What to say, the newest first: a new one that `cuts` stops the one being said.
struct Say {
    text: String,
    cuts: bool,
}

fn speak(rx: Receiver<Say>) {
    let lang = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    let v = voice(&lang);
    let mut queue: Vec<String> = Vec::new();
    let mut now: Option<(Child, Child)> = None;
    let stop = |now: &mut Option<(Child, Child)>| {
        if let Some((mut a, mut b)) = now.take() {
            let _ = (a.kill(), b.kill(), a.wait(), b.wait());
        }
    };
    loop {
        let got = if now.is_none() && queue.is_empty() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(Duration::from_millis(30)) };
        match got {
            Ok(s) => {
                if s.cuts {
                    queue.clear();
                    stop(&mut now);
                }
                if !s.text.is_empty() {
                    queue.push(s.text);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return stop(&mut now),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if now.as_mut().is_some_and(|(_, b)| !matches!(b.try_wait(), Ok(None))) {
            stop(&mut now);
        }
        if now.is_none() && !queue.is_empty() {
            let t = queue.remove(0);
            // (for a test: what is said, as words)
            if let Some(f) = std::env::var_os("HEARTH_READER_LOG") {
                use std::io::Write;
                let _ = std::fs::File::options().append(true).create(true).open(f).map(|mut f| writeln!(f, "{t}"));
            }
            now = start(&v, &t);
        }
    }
}

fn start(voice: &str, text: &str) -> Option<(Child, Child)> {
    use std::io::Write;
    let mut a = Command::new("espeak-ng").args(["-v", voice, "-s", "190", "--stdin", "--stdout"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let _ = a.stdin.take().map(|mut i| i.write_all(text.as_bytes()));
    // The words as numbers, one channel, 22050 a second; a WAV head in front that isn't sound (44 bytes, half a millisecond).
    let b = Command::new("pw-cat").args(["-p", "--raw", "--rate", "22050", "--channels", "1", "--format", "s16", "--media-role", "Accessibility", "-"]).stdin(a.stdout.take()?).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    match b {
        Ok(b) => Some((a, b)),
        Err(e) => {
            eprintln!("pw-cat: {e}");
            let _ = (a.kill(), a.wait());
            None
        }
    }
}

// ------------------------------------------------------------------ the words

/// States by their number in AT-SPI.
const CHECKED: u32 = 4;
const EXPANDABLE: u32 = 9;
const EXPANDED: u32 = 10;
const SELECTED: u32 = 23;
const SENSITIVE: u32 = 24;

fn is(states: &[u32], n: u32) -> bool {
    states.get((n / 32) as usize).is_some_and(|w| w >> (n % 32) & 1 == 1)
}

/// What a person hears about a control: its name, what it is, how it stands.
fn describe(name: &str, role: &str, about: &str, states: &[u32], value: Option<f64>, text: &str) -> String {
    let mut v: Vec<String> = Vec::new();
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut add = |s: String| {
        if !s.is_empty() && !v.contains(&s) {
            v.push(s);
        }
    };
    add(plain(name));
    let role = match role {
        "push button" | "button" => "button",
        "toggle button" => "toggle button",
        "check box" | "check menu item" => "check box",
        "radio button" | "radio menu item" => "choice",
        "text" | "entry" => "text box",
        "password text" => "password box",
        "page tab" => "tab",
        "combo box" => "drop-down",
        "spin button" => "number",
        "filler" | "panel" | "unknown" | "invalid" | "label" | "static" | "frame" | "layered pane" | "section" | "" => "",
        r => r,
    };
    add(role.to_string());
    if matches!(role, "check box" | "toggle button" | "choice" | "switch") {
        add(if is(states, CHECKED) { "on" } else { "off" }.into());
    }
    if is(states, EXPANDABLE) {
        add(if is(states, EXPANDED) { "open" } else { "closed" }.into());
    }
    if is(states, SELECTED) && matches!(role, "tab" | "list item" | "menu item" | "table cell") {
        add("selected".into());
    }
    if let Some(n) = value.filter(|_| matches!(role, "slider" | "number" | "progress bar" | "scroll bar" | "dial")) {
        add(format!("{}", (n * 100.0).round() / 100.0));
    }
    match role {
        "password box" => {}
        "text box" => add(plain(text).chars().take(300).collect()),
        _ => {}
    }
    if !states.is_empty() && !is(states, SENSITIVE) && !role.is_empty() {
        add("not available".into());
    }
    if plain(about) != plain(name) {
        add(plain(about));
    }
    v.join(", ")
}

/// A letter as it's said: some have no sound of their own.
fn letter(c: &str) -> String {
    match c {
        " " | "\u{a0}" => "space",
        "\n" => "new line",
        "\t" => "tab",
        "." => "dot",
        "," => "comma",
        "-" => "dash",
        "_" => "underscore",
        "/" => "slash",
        "\\" => "backslash",
        ":" => "colon",
        ";" => "semicolon",
        "(" => "open bracket",
        ")" => "close bracket",
        "'" => "apostrophe",
        "\"" => "quote",
        "!" => "exclamation mark",
        "?" => "question mark",
        "@" => "at",
        c if c.chars().next().is_some_and(char::is_uppercase) => return format!("capital {c}"),
        c => c,
    }.into()
}

// ------------------------------------------------------------------ the accessibility bus

struct Bus(Connection);
impl Bus {
    fn ask<T: for<'d> zbus::zvariant::DynamicDeserialize<'d>>(&self, who: &str, path: &str, iface: &str, what: &str, body: &(impl zbus::export::serde::Serialize + zbus::zvariant::DynamicType)) -> Option<T> {
        self.0.call_method(Some(who), path, Some(iface), what, body).ok()?.body().deserialize::<T>().ok()
    }
    fn property(&self, who: &str, path: &str, iface: &str, name: &str) -> Option<OwnedValue> {
        self.ask(who, path, "org.freedesktop.DBus.Properties", "Get", &(iface, name))
    }
    fn word(&self, who: &str, path: &str, name: &str) -> String {
        self.property(who, path, "org.a11y.atspi.Accessible", name).and_then(|v| String::try_from(v).ok()).unwrap_or_default()
    }
    fn role(&self, who: &str, path: &str) -> String {
        self.ask(who, path, "org.a11y.atspi.Accessible", "GetRoleName", &()).unwrap_or_default()
    }
    fn text(&self, who: &str, path: &str, from: i32, to: i32) -> String {
        self.ask(who, path, "org.a11y.atspi.Text", "GetText", &(from, to)).unwrap_or_default()
    }
    fn describe(&self, who: &str, path: &str) -> (String, String) {
        let role = self.role(who, path);
        let states: Vec<u32> = self.ask(who, path, "org.a11y.atspi.Accessible", "GetState", &()).unwrap_or_default();
        let value = matches!(role.as_str(), "slider" | "spin button" | "progress bar" | "dial").then(|| self.property(who, path, "org.a11y.atspi.Value", "CurrentValue").and_then(|v| f64::try_from(v).ok())).flatten();
        let text = if matches!(role.as_str(), "text" | "entry") { self.text(who, path, 0, 300) } else { String::new() };
        (describe(&self.word(who, path, "Name"), &role, &self.word(who, path, "Description"), &states, value, &text), role)
    }
}

/// The session's accessibility bus, with everyone told a reader is there (toolkits say nothing before that).
fn bus(on: bool) -> Result<Connection, String> {
    let s = Connection::session().map_err(|e| format!("no desktop to read here: {e}"))?;
    let e = |e: zbus::Error| format!("the accessibility bus didn't answer: {e}");
    let address: String = s.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.a11y.Bus"), "GetAddress", &()).map_err(e)?.body().deserialize().map_err(|e| e.to_string())?;
    for p in ["IsEnabled", "ScreenReaderEnabled"] {
        // (whoever turned accessibility on for something else keeps it)
        if on || p == "ScreenReaderEnabled" {
            s.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.freedesktop.DBus.Properties"), "Set", &("org.a11y.Status", p, Value::from(on))).map_err(e)?;
        }
    }
    let address: zbus::Address = address.as_str().try_into().map_err(|e: zbus::Error| e.to_string())?;
    zbus::blocking::connection::Builder::address(address).and_then(|b| b.build()).map_err(e)
}

const EVENTS: [&str; 9] = ["object:state-changed:focused", "object:state-changed:checked", "object:text-caret-moved", "object:text-changed:insert", "object:property-change:accessible-value", "object:active-descendant-changed", "object:announcement", "window:activate", "focus:"];

/// Whether the accessibility bus was running before anyone here asked for it.
fn there() -> bool {
    Connection::session().ok().and_then(|s| s.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &("org.a11y.Bus",)).ok()?.body().deserialize().ok()).unwrap_or(false)
}

/// Gets the programs that were open before the reader to talk to it.
/// - The bus may have started with "a reader is there" already on (Settings notes it before it starts this): then nobody is ever told that it
///   changed, and a program that listens for the change stays silent. So on a new bus it's switched off and on once.
/// - Qt asks once what is listened for and only then starts listening for changes to that (6.8.3, AtSpiAdaptor's constructor): what was asked
///   for in between it never hears of. Asked for again a little later, it looks again. (Asking twice sends nothing twice.)
fn join(bus: &Bus, new: bool) {
    let registry = "org.a11y.atspi.Registry";
    let note = |when: &str| {
        // (for a test: who can be heard)
        if let Some(f) = std::env::var_os("HEARTH_READER_LOG") {
            use std::io::Write;
            let who: Vec<(String, zbus::zvariant::OwnedObjectPath)> = bus.ask(registry, "/org/a11y/atspi/accessible/root", "org.a11y.atspi.Accessible", "GetChildren", &()).unwrap_or_default();
            let names: Vec<String> = who.iter().map(|(w, p)| bus.word(w, p.as_str(), "Name")).collect();
            let _ = std::fs::File::options().append(true).create(true).open(f).map(|mut f| writeln!(f, "({when}: {} can be heard: {})", names.len(), names.join(", ")));
        }
    };
    std::thread::sleep(Duration::from_millis(800));
    note("at first");
    if new {
        if let Ok(s) = Connection::session() {
            for on in [false, true] {
                for p in ["ScreenReaderEnabled", "IsEnabled"] {
                    let _ = s.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.freedesktop.DBus.Properties"), "Set", &("org.a11y.Status", p, Value::from(on)));
                }
            }
        }
    }
    for wait in [1, 2, 5] {
        std::thread::sleep(Duration::from_secs(wait));
        if bus.0.call_method(Some(registry), "/org/a11y/atspi/registry", Some(registry), "RegisterEvent", &("focus:", Vec::<String>::new(), "")).is_err() {
            let _ = bus.0.call_method(Some(registry), "/org/a11y/atspi/registry", Some(registry), "RegisterEvent", &("focus:",));
        }
        note("then");
    }
}

fn follow(say: &Sender<Say>) -> Result<(), String> {
    let new = !there();
    let bus = Bus(bus(true)?);
    let e = |e: zbus::Error| e.to_string();
    for ev in EVENTS {
        // (newer registries want what is needed with it too; both are tried)
        if bus.0.call_method(Some("org.a11y.atspi.Registry"), "/org/a11y/atspi/registry", Some("org.a11y.atspi.Registry"), "RegisterEvent", &(ev, Vec::<String>::new(), "")).is_err() {
            bus.0.call_method(Some("org.a11y.atspi.Registry"), "/org/a11y/atspi/registry", Some("org.a11y.atspi.Registry"), "RegisterEvent", &(ev,)).map_err(e)?;
        }
    }
    for i in ["Object", "Window", "Focus"] {
        bus.0.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(format!("type='signal',interface='org.a11y.atspi.Event.{i}'"),)).map_err(e)?;
    }
    let tell = |text: String, cuts: bool| {
        let _ = say.send(Say { text, cuts });
    };
    tell("Screen reader on".into(), false);
    // Programs that were open already (the desktop itself) join only now.
    let again = Bus(bus.0.clone());
    std::thread::spawn(move || join(&again, new));
    // Who has the keyboard: (program, place, what it is), and where its text cursor was.
    let mut focus = (String::new(), String::new(), String::new());
    let (mut at, mut typed, mut last) = (0i32, Instant::now(), String::new());
    for m in MessageIterator::from(&bus.0) {
        let m = m.map_err(e)?;
        let h = m.header();
        let (Some(member), Some(who), Some(path), Some(iface)) = (h.member().map(|x| x.to_string()), h.sender().map(|x| x.to_string()), h.path().map(|x| x.to_string()), h.interface().map(|x| x.to_string())) else { continue };
        if !iface.starts_with("org.a11y.atspi.Event.") {
            continue;
        }
        // (detail, two numbers, what it's about, more)
        let body = m.body();
        let Ok((detail, one, _, about)) = body.deserialize::<(String, i32, i32, OwnedValue)>().or_else(|_| {
            body.deserialize::<(String, i32, i32, OwnedValue, OwnedValue)>().map(|b| (b.0, b.1, b.2, b.3)).or_else(|_| body.deserialize::<(String, i32, i32, OwnedValue, std::collections::HashMap<String, OwnedValue>)>().map(|b| (b.0, b.1, b.2, b.3)))
        }) else { continue };
        let mine = focus.0 == who && focus.1 == path;
        let mut look = |who: String, path: String, focus: &mut (String, String, String), at: &mut i32| {
            let (text, role) = bus.describe(&who, &path);
            *at = bus.property(&who, &path, "org.a11y.atspi.Text", "CaretOffset").and_then(|v| i32::try_from(v).ok()).unwrap_or(0);
            *focus = (who, path, role);
            // The same words for the same thing aren't said twice in a row.
            let key = format!("{} {} {text}", focus.0, focus.1);
            if !text.is_empty() && key != last {
                tell(text, true);
            }
            last = key;
        };
        match (member.as_str(), detail.as_str()) {
            ("StateChanged", "focused") if one == 1 => look(who, path, &mut focus, &mut at),
            ("Focus", _) => look(who, path, &mut focus, &mut at),
            ("StateChanged", "checked") if mine => tell(if one == 1 { "on" } else { "off" }.into(), true),
            ("ActiveDescendantChanged", _) if mine => {
                if let Value::Structure(s) = &*about {
                    if let [Value::Str(w), Value::ObjectPath(p)] = s.fields() {
                        tell(bus.describe(w, p).0, true);
                    }
                }
            }
            ("Activate", _) if iface.ends_with("Window") => tell(bus.word(&who, &path, "Name"), true),
            ("Announcement", _) => tell(String::try_from(about).unwrap_or_default(), false),
            ("PropertyChange", "accessible-value") if mine => {
                if let Some(v) = bus.property(&who, &path, "org.a11y.atspi.Value", "CurrentValue").and_then(|v| f64::try_from(v).ok()) {
                    tell(format!("{}", (v * 100.0).round() / 100.0), true);
                }
            }
            ("TextChanged", d) if mine && d.starts_with("insert") => {
                typed = Instant::now();
                let t = String::try_from(about).unwrap_or_default();
                // What's typed into a password box is never said, not even how it sounds.
                let t = if focus.2 == "password text" { "star".to_string() } else if t.chars().count() == 1 { letter(&t) } else { t.chars().take(200).collect() };
                tell(t, true);
            }
            ("TextCaretMoved", _) if mine => {
                let before = std::mem::replace(&mut at, one);
                if typed.elapsed() < Duration::from_millis(250) || before == one || focus.2 == "password text" {
                    continue;
                }
                if (one - before).abs() == 1 {
                    tell(letter(&bus.text(&who, &path, one, one + 1)), true);
                } else {
                    // Further: the line it's on now.
                    let t = bus.ask::<(String, i32, i32)>(&who, &path, "org.a11y.atspi.Text", "GetStringAtOffset", &(one, 3u32)).map(|t| t.0).unwrap_or_default();
                    tell(if t.trim().is_empty() { "empty line".into() } else { t }, true);
                }
            }
            _ => {}
        }
    }
    Err("the accessibility bus went away".into())
}

/// The others of this name that run as this person.
fn others() -> Vec<i32> {
    let me = std::process::id().to_string();
    let uid = unsafe { libc::getuid() };
    names("/proc").into_iter().filter(|p| p.bytes().all(|b| b.is_ascii_digit()) && *p != me && read(format!("/proc/{p}/comm")) == "orca")
        .filter(|p| read(format!("/proc/{p}/status")).lines().find_map(|l| l.strip_prefix("Uid:")?.split_whitespace().next()?.parse::<u32>().ok()) == Some(uid)).filter_map(|p| p.parse().ok()).collect()
}

fn end_others() {
    for p in others() {
        unsafe { libc::kill(p, libc::SIGTERM) };
    }
    let begun = Instant::now();
    while !others().is_empty() && begun.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn command(args: &[String]) -> R {
    if args.iter().any(|a| a == "--quit") {
        end_others();
        let _ = bus(false);
        return Ok(());
    }
    if !others().is_empty() {
        if !args.iter().any(|a| a == "--replace") {
            return Err("the screen reader is already on".into());
        }
        end_others();
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || speak(rx));
    // The bus may come back (it ends with the last program that used it): tried again, not for ever.
    let mut tries = 0;
    loop {
        let begun = Instant::now();
        let Err(why) = follow(&tx) else { return Ok(()) };
        tries = if begun.elapsed() > Duration::from_secs(60) { 1 } else { tries + 1 };
        if tries > 5 {
            return Err(why.into());
        }
        eprintln!("{why}");
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states(on: &[u32]) -> Vec<u32> {
        on.iter().fold(vec![0, 0], |mut v, n| {
            v[(*n / 32) as usize] |= 1 << (n % 32);
            v
        })
    }

    #[test]
    fn what_a_person_hears() {
        let ok = states(&[SENSITIVE]);
        assert_eq!(describe("Save", "push button", "", &ok, None, ""), "Save, button");
        assert_eq!(describe("Dark mode", "check box", "Windows and menus", &states(&[SENSITIVE, CHECKED]), None, ""), "Dark mode, check box, on, Windows and menus");
        assert_eq!(describe("Volume", "slider", "", &ok, Some(0.4000001), ""), "Volume, slider, 0.4");
        assert_eq!(describe("Search", "text", "", &ok, None, "cats  and\ndogs"), "Search, text box, cats and dogs");
        assert_eq!(describe("Password", "password text", "", &ok, None, "secret"), "Password, password box");
        assert_eq!(describe("Eject", "push button", "", &states(&[1]), None, ""), "Eject, button, not available");
        assert_eq!(describe("", "panel", "", &ok, None, ""), "");
    }

    #[test]
    fn letters_and_voices() {
        assert_eq!((letter("a").as_str(), letter("A").as_str(), letter(" ").as_str()), ("a", "capital A", "space"));
        for (l, v) in [("en_US.UTF-8", "en-us"), ("", "en-us"), ("C.UTF-8", "en-us"), ("es_MX.UTF-8", "es"), ("pt_BR", "pt-br"), ("zh_CN.UTF-8", "cmn")] {
            assert_eq!(voice(l), v, "{l}");
        }
    }
}
