//! Reading the screen as words (board "See"): the front window's buttons, boxes, tabs and links, numbered, each with
//! its place on the screen when the app says where it is. From the accessibility tree that apps publish for screen
//! readers (see.py, built into this program and run with Hearth OS's own python3); a window that publishes nothing
//! (a game, a Hearth app, a picture) is looked at in a screenshot instead (look.rs).

use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::time::Duration;

const SCRIPT: &str = include_str!("see.py");

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    pub id: usize,
    pub role: String,
    pub name: String,
    pub value: String,
    /// x, y, width, height on the screen (None: the app doesn't say)
    pub place: Option<(i32, i32, i32, i32)>,
    pub enabled: bool,
    pub focused: bool,
    pub checked: bool,
    pub can_press: bool,
    pub can_type: bool,
    /// a password box: what's in it is never read or shown, and Hearth Pilot never types in it
    pub secret: bool,
    pub bus: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Screen {
    pub found: bool,
    pub why: String,
    pub app: String,
    pub window: String,
    pub elements: Vec<Element>,
    /// there was more than could be read in time
    pub cut: bool,
    pub ms: u64,
    /// how sure the boxes are to be on the screen: "screen" (the app said), "firebox" (moved by where Firebox says
    /// the window is) or "window" (only inside the window, and where the window is isn't known)
    pub placed: String,
    /// the whole screen in the boxes' own numbers (Firebox's), so a box can be clicked as a share of it
    pub screen: Option<(f64, f64, f64, f64)>,
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

pub fn parse(v: &Value) -> Screen {
    let mut elements = Vec::new();
    // boxes only inside a window that can't be placed would put numbers in the wrong spots: no places then, and the
    // numbers come from a picture of the screen instead (pressing by name still works, it needs no place)
    let unsure = v.get("placed").and_then(Value::as_str) == Some("window");
    for e in v.get("elements").and_then(Value::as_array).cloned().unwrap_or_default() {
        let place = e.get("box").and_then(Value::as_array).and_then(|b| {
            let n: Vec<i32> = b.iter().filter_map(Value::as_i64).map(|x| x as i32).collect();
            (!unsure && n.len() == 4 && n[2] > 0 && n[3] > 0 && n[0] > -10000 && n[1] > -10000).then(|| (n[0], n[1], n[2], n[3]))
        });
        let secret = e.get("secret").and_then(Value::as_bool).unwrap_or(false);
        elements.push(Element {
            id: elements.len() + 1,
            role: text(&e, "role"),
            name: text(&e, "name"),
            value: if secret { String::new() } else { text(&e, "value") },
            place,
            enabled: e.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            focused: e.get("focused").and_then(Value::as_bool).unwrap_or(false),
            checked: e.get("checked").and_then(Value::as_bool).unwrap_or(false),
            can_press: e.get("can_press").and_then(Value::as_bool).unwrap_or(false),
            can_type: e.get("can_type").and_then(Value::as_bool).unwrap_or(false),
            secret,
            bus: text(&e, "bus"),
            path: text(&e, "path"),
        });
    }
    Screen {
        found: v.get("found").and_then(Value::as_bool).unwrap_or(false),
        why: text(v, "why"),
        app: text(v, "app"),
        window: text(v, "window"),
        elements,
        cut: v.get("cut").and_then(Value::as_bool).unwrap_or(false),
        ms: v.get("ms").and_then(Value::as_u64).unwrap_or(0),
        placed: text(v, "placed"),
        screen: v.get("screen").and_then(Value::as_array).and_then(|b| {
            let n: Vec<f64> = b.iter().filter_map(Value::as_f64).collect();
            (n.len() == 4 && n[2] > 0.0 && n[3] > 0.0).then(|| (n[0], n[1], n[2], n[3]))
        }),
    }
}

/// Runs see.py with these words, stopped after `secs` if it doesn't answer.
fn script(args: &[&str], secs: u64) -> Value {
    let mut c = Command::new("python3");
    c.arg("-c").arg(SCRIPT).args(args).envs(hearth_helper::tools::session::env()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(_) => return json!({"found": false, "done": false, "why": "python3 isn't on this PC"}),
    };
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > Duration::from_secs(secs) => {
                let _ = child.kill();
                let _ = child.wait();
                return json!({"found": false, "done": false, "why": "the screen reader didn't answer in time"});
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => return json!({"found": false, "done": false, "why": "the screen reader couldn't be waited for"}),
        }
    }
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        use std::io::Read;
        let _ = o.read_to_string(&mut out);
    }
    serde_json::from_str(out.lines().last().unwrap_or("").trim()).unwrap_or_else(|_| json!({"found": false, "done": false, "why": "the screen reader's answer couldn't be read"}))
}

/// The front window, read now.
pub fn read() -> Screen {
    parse(&script(&["read"], 4))
}

/// Presses a control the way a screen reader does (no pointer moves): Ok, or why not.
pub fn press(e: &Element) -> Result<(), String> {
    act("press", e)
}

/// Puts the keyboard in a text box.
pub fn focus(e: &Element) -> Result<(), String> {
    act("focus", e)
}

fn act(what: &str, e: &Element) -> Result<(), String> {
    if e.bus.is_empty() || e.path.is_empty() {
        return Err("that control can't be reached".into());
    }
    let v = script(&[what, e.bus.as_str(), e.path.as_str()], 3);
    if v.get("done").and_then(Value::as_bool).unwrap_or(false) {
        Ok(())
    } else {
        Err(text(&v, "why"))
    }
}

/// The controls as the planner is shown them: one short line each ("12 button Install", "4 text box Name = Sam").
/// A role in the words the AI (and the "What Hearth Pilot gets" panel) uses.
pub fn role_words(role: &str) -> &str {
    match role {
        "push button" | "button" | "toggle button" => "button",
        "entry" | "text" | "search box" => "text box",
        "password text" => "password box",
        "page tab" => "tab",
        r => r,
    }
}

pub fn lines(s: &Screen) -> String {
    let mut out = String::new();
    for e in &s.elements {
        let role = role_words(&e.role);
        out.push_str(&format!("{} {}", e.id, role));
        if !e.name.is_empty() {
            out.push_str(&format!(" \u{201c}{}\u{201d}", e.name));
        }
        if !e.value.is_empty() {
            out.push_str(&format!(" = \u{201c}{}\u{201d}", e.value.chars().take(80).collect::<String>()));
        }
        let mut marks = Vec::new();
        if !e.enabled {
            marks.push("off");
        }
        if e.focused {
            marks.push("has the keyboard");
        }
        if e.checked {
            marks.push("ticked");
        }
        if !marks.is_empty() {
            out.push_str(&format!(" ({})", marks.join(", ")));
        }
        out.push('\n');
    }
    out
}

/// The controls with this name: a whole-word match first, then any that start with it.
pub fn named<'a>(s: &'a Screen, name: &str) -> Vec<&'a Element> {
    let want = name.trim().to_lowercase();
    let exact: Vec<&Element> = s.elements.iter().filter(|e| e.can_press && e.enabled && e.name.to_lowercase() == want).collect();
    if !exact.is_empty() {
        return exact;
    }
    s.elements.iter().filter(|e| e.can_press && e.enabled && e.name.to_lowercase().starts_with(&want)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Screen {
        parse(&json!({"found": true, "app": "Files", "window": "Videos", "cut": false, "ms": 140, "elements": [
            {"role": "push button", "name": "Install", "box": [100, 336, 78, 38], "enabled": true, "can_press": true, "bus": ":1.4", "path": "/a/1"},
            {"role": "push button", "name": "Install Steam", "box": [0, 0, 0, 0], "enabled": true, "can_press": true, "bus": ":1.4", "path": "/a/2"},
            {"role": "entry", "name": "Name", "value": "Sam", "focused": true, "can_type": true, "bus": ":1.4", "path": "/a/3"},
            {"role": "password text", "name": "Password", "value": "hunter2", "secret": true, "can_type": true},
            {"role": "push button", "name": "Send", "enabled": false, "can_press": true}
        ]}))
    }

    #[test]
    fn the_screen_is_read_into_numbered_controls() {
        let s = sample();
        assert!(s.found);
        assert_eq!(s.elements.len(), 5);
        assert_eq!(s.elements[0].place, Some((100, 336, 78, 38)));
        assert_eq!(s.elements[1].place, None, "a box with no size isn't a place");
        assert_eq!(s.elements[3].value, "", "a password box's text is never kept");
        let l = lines(&s);
        assert!(l.contains("1 button \u{201c}Install\u{201d}"));
        assert!(l.contains("3 text box \u{201c}Name\u{201d} = \u{201c}Sam\u{201d} (has the keyboard)"));
        assert!(l.contains("4 password box \u{201c}Password\u{201d}\n"));
        assert!(l.contains("5 button \u{201c}Send\u{201d} (off)"));
        assert!(!l.contains("hunter2"));
    }

    #[test]
    fn a_name_finds_the_exact_control_first() {
        let s = sample();
        assert_eq!(named(&s, "install").len(), 1);
        assert_eq!(named(&s, "Inst").len(), 2);
        assert!(named(&s, "send").is_empty(), "a control that's off can't be pressed");
    }

    #[test]
    fn boxes_in_a_window_that_cant_be_placed_arent_used() {
        let e = json!([{"role": "push button", "name": "OK", "box": [10, 20, 60, 30], "can_press": true}]);
        let s = parse(&json!({"found": true, "placed": "window", "elements": e}));
        assert_eq!(s.elements[0].place, None);
        assert_eq!(s.placed, "window");
        let s = parse(&json!({"found": true, "placed": "firebox", "screen": [0, 0, 1920, 1080], "elements": e}));
        assert_eq!(s.elements[0].place, Some((10, 20, 60, 30)));
        assert_eq!(s.screen, Some((0.0, 0.0, 1920.0, 1080.0)));
        assert_eq!(parse(&json!({"screen": [0, 0, 0, 0]})).screen, None);
    }

    #[test]
    fn nothing_found_says_why() {
        let s = parse(&json!({"found": false, "why": "no window in front publishes its controls"}));
        assert!(!s.found && s.elements.is_empty() && s.why.contains("publishes"));
        assert!(press(&Element::default()).unwrap_err().contains("can't be reached"));
    }
}
