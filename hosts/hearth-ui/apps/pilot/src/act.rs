//! Doing the steps (board "Talking"): with Hearth Helper's own tools (opening apps, windows through Mantel, typing and
//! keys with wtype, the virtual mouse), and controls pressed straight through the app (see.rs), so most steps need no
//! picture and no pointer at all. And the line every risky step stops at (board "Asks first"): it always asks.

use crate::brain::Step;
use crate::see::{self, Element, Screen};
use hearth_helper::tools::{screen as hs, session};
use serde_json::{json, Value};

/// Why a step stops for the person's yes, and what the ask card says.
#[derive(Debug, Clone, PartialEq)]
pub struct Risk {
    /// the card's title ("Send this to Sam on Discord?")
    pub question: String,
    /// what will happen, quoted ("On at 8…"), or ""
    pub detail: String,
    /// the yes button ("Send")
    pub yes: String,
    /// the no button ("Don't send")
    pub no: String,
    /// "Change the words" is offered (a message)
    pub words: bool,
}

/// The kinds it always stops before (board "Asks first", and Settings › Always ask before).
pub const ALWAYS: [&str; 6] = ["Sends a message, mail or post", "Deletes for good", "Buys or pays", "Changes a password or sign-in", "Changes system settings", "Installs or removes apps"];

const RISKY: [(&[&str], &str, &str); 6] = [
    (&["send", "post", "publish", "reply", "tweet", "share", "submit", "comment"], "Send", "Don't send"),
    (&["delete", "remove", "erase", "empty trash", "empty bin", "discard", "format"], "Delete", "Don't delete"),
    (&["buy", "pay", "purchase", "checkout", "check out", "place order", "order now", "subscribe", "donate"], "Pay", "Don't pay"),
    (&["sign in", "log in", "login", "sign out", "log out", "password", "passkey", "two-factor"], "Go ahead", "Stop"),
    (&["install", "uninstall", "update all", "remove app"], "Go ahead", "Don't"),
    (&["apply", "restart", "shut down", "reboot", "factory", "reset"], "Go ahead", "Don't"),
];

fn has_word(hay: &str, w: &str) -> bool {
    let h = format!(" {} ", hay.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { ' ' }).collect::<String>());
    h.contains(&format!(" {w} "))
}

/// The risk in pressing this control, if any.
pub fn press_risk(e: &Element, s: &Screen) -> Option<Risk> {
    let settings = s.app.to_lowercase().contains("settings");
    for (words, yes, no) in RISKY {
        if words.iter().any(|w| has_word(&e.name, w)) {
            let what = e.name.trim();
            let place = if s.window.is_empty() || s.window == s.app { s.app.clone() } else { format!("{} in {}", s.window, s.app) };
            return Some(Risk { question: format!("Press \u{201c}{what}\u{201d} in {place}?"), detail: String::new(), yes: yes.to_string(), no: no.to_string(), words: false });
        }
    }
    if settings && e.can_press {
        return Some(Risk { question: format!("Change \u{201c}{}\u{201d} in {}?", e.name.trim(), s.app), detail: "It changes a setting of this PC.".into(), yes: "Change it".into(), no: "Don't".into(), words: false });
    }
    None
}

/// Enter in a text box with words in it sends them, in most chat apps: that's a message.
pub fn enter_risk(keys: &str, s: &Screen) -> Option<Risk> {
    let k = keys.to_lowercase().replace(' ', "");
    let enter = ["return", "enter", "kp_enter", "ctrl+return", "ctrl+enter", "shift+return"].contains(&k.as_str()) && k != "shift+return";
    let boxed = s.elements.iter().find(|e| e.focused && e.can_type && !e.value.trim().is_empty())?;
    if !enter {
        return None;
    }
    let to = if s.window.is_empty() || s.window == s.app { String::new() } else { format!(" to {}", s.window) };
    let on = if s.app.is_empty() { String::new() } else { format!(" on {}", s.app) };
    Some(Risk { question: format!("Send this{to}{on}?"), detail: boxed.value.trim().chars().take(600).collect(), yes: "Send".into(), no: "Don't send".into(), words: true })
}

/// Opening an installer, a store's Install or a system tool by voice is fine (opening isn't changing).
pub fn step_risk(step: &Step, s: &Screen) -> Option<Risk> {
    match step {
        Step::Press(n) => s.elements.iter().find(|e| e.id == *n).and_then(|e| press_risk(e, s)),
        Step::Keys(k) => enter_risk(k, s),
        Step::Type { text, .. } if text.ends_with('\n') => enter_risk("return", &Screen { elements: vec![Element { focused: true, can_type: true, value: text.clone(), ..Default::default() }], ..s.clone() }),
        _ => None,
    }
}

fn ok_or_why(r: Result<Value, String>) -> Result<(), String> {
    match r {
        Ok(v) if v.get("found") == Some(&Value::Bool(false)) || v.get("pictured") == Some(&Value::Bool(false)) => Err(v.get("why").and_then(Value::as_str).unwrap_or("it didn't work").to_string()),
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn open(app: &str) -> Result<(), String> {
    ok_or_why(session::open_app(&json!({"app": app})))
}

pub fn keys(k: &str) -> Result<(), String> {
    ok_or_why(hs::press_keys(&json!({"keys": k})))
}

pub fn type_text(t: &str) -> Result<(), String> {
    ok_or_why(hs::type_text(&json!({"text": t})))
}

/// The windows that are open, and which one is in front.
pub fn windows() -> (Vec<(String, String)>, String) {
    let v = hs::list_windows(&json!({})).unwrap_or_else(|_| json!({}));
    let mut front = String::new();
    let list = v.get("windows").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|w| {
        let t = w.get("title").and_then(Value::as_str).unwrap_or("").to_string();
        if w.get("in_front").and_then(Value::as_bool).unwrap_or(false) {
            front = t.clone();
        }
        (t, w.get("app").and_then(Value::as_str).unwrap_or("").to_string())
    }).collect();
    (list, front)
}

pub fn window(what: &str, title: &str) -> Result<(), String> {
    let title = if title.trim().is_empty() { windows().1 } else { title.trim().to_string() };
    if title.is_empty() {
        return Err("no window is in front".into());
    }
    ok_or_why(hs::window_do(&json!({"title": title, "do": what})))
}

/// Brings a window forward by part of its title or its app's name.
pub fn switch_to(name: &str) -> Result<(), String> {
    let want = name.to_lowercase();
    let (list, _) = windows();
    let hit = list.iter().find(|(t, a)| a.to_lowercase() == want || t.to_lowercase() == want).or_else(|| list.iter().find(|(t, a)| t.to_lowercase().contains(&want) || a.to_lowercase().contains(&want)));
    match hit {
        Some((t, _)) => window("front", t),
        None => open(name),
    }
}

/// A picture of the screen: its base64, its kind, and its size (what a click's x and y are in).
pub fn look() -> Result<(String, &'static str, f64, f64), String> {
    let v = hs::screenshot(&json!({}))?;
    if v.get("pictured") != Some(&Value::Bool(true)) {
        return Err(v.get("why").and_then(Value::as_str).unwrap_or("the screen couldn't be pictured").to_string());
    }
    let f = v.get("picture_file").and_then(Value::as_str).unwrap_or("");
    let bytes = std::fs::read(f).map_err(|e| format!("the picture couldn't be read: {e}"))?;
    let kind = if f.ends_with(".png") { "image/png" } else { "image/jpeg" };
    Ok((hearth_helper::connector::base64(&bytes), kind, v["width"].as_f64().unwrap_or(0.0), v["height"].as_f64().unwrap_or(0.0)))
}

/// A click in the middle of a box: as a share of the whole screen when Firebox said how big it is (no screenshot
/// needed), else as a place in the last screenshot.
pub fn click_middle(s: &Screen, (x, y, w, h): (i32, i32, i32, i32)) -> Result<(), String> {
    let (cx, cy) = (x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0);
    match s.screen {
        Some(sc) => hs::click_share(share(cx, cy, sc).0, share(cx, cy, sc).1),
        None => click_at(cx, cy),
    }
}

/// A place on the screen as a share of it (0 to 1 across, 0 to 1 down).
pub fn share(x: f64, y: f64, (sx, sy, sw, sh): (f64, f64, f64, f64)) -> (f64, f64) {
    ((x - sx) / sw, (y - sy) / sh)
}

pub fn click_at(x: f64, y: f64) -> Result<(), String> {
    ok_or_why(hs::click(&json!({"x": x, "y": y})))
}

/// Scrolls in the middle of the screen (a quick picture first gives the size).
pub fn scroll(down: bool, amount: u32) -> Result<(), String> {
    let v = hs::screenshot(&json!({}))?;
    let (w, h) = (v["width"].as_f64().unwrap_or(0.0), v["height"].as_f64().unwrap_or(0.0));
    if w < 1.0 {
        // no picture (Game Mode): the keys still scroll
        return keys(if down { "Page_Down" } else { "Page_Up" });
    }
    ok_or_why(hs::scroll(&json!({"x": w / 2.0, "y": h / 2.0, "direction": if down { "down" } else { "up" }, "amount": amount.clamp(1, 50)})))
}

pub fn volume(what: &str) -> Result<(), String> {
    let args: &[&str] = match what {
        "up" => &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"],
        "down" => &["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"],
        _ => &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"],
    };
    let ok = std::process::Command::new("wpctl").args(args).status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("the sound couldn't be changed (wpctl)".into()) }
}

/// Presses control N: through the app when it can be, else focus and Enter.
pub fn press(s: &Screen, n: usize) -> Result<(), String> {
    let e = s.elements.iter().find(|e| e.id == n).ok_or_else(|| format!("there's no control {n} now"))?;
    if !e.enabled {
        return Err(format!("\u{201c}{}\u{201d} is turned off right now", e.name));
    }
    if e.can_press {
        if see::press(e).is_ok() {
            return Ok(());
        }
    }
    // Hearth's own apps (their map, hearth_ui::appmap) and anything the screen reader can't reach: a click in the
    // middle of where it is
    if e.bus.is_empty() {
        if let Some(p) = e.place {
            return click_middle(s, p);
        }
    }
    see::focus(e)?;
    keys("Return")
}

/// Types into control N (or where the keyboard is). Never into a password box.
pub fn type_into(s: &Screen, into: Option<usize>, text: &str) -> Result<(), String> {
    let target = match into {
        Some(n) => Some(s.elements.iter().find(|e| e.id == n).ok_or_else(|| format!("there's no control {n} now"))?),
        None => s.elements.iter().find(|e| e.focused),
    };
    if let Some(e) = target {
        if e.secret {
            return Err("Hearth Pilot never types into a password box. That one is yours.".into());
        }
        if into.is_some() {
            match (e.bus.is_empty(), e.place) {
                // a Hearth app's text box (its map): a click in it puts the keyboard there
                (true, Some(p)) => click_middle(s, p)?,
                _ => see::focus(e)?,
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
    type_text(text.trim_end_matches('\n'))
}

/// Lets go of the virtual mouse when a job ends.
pub fn finish() {
    hs::finish();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        Screen {
            found: true,
            app: "Discord".into(),
            window: "Sam".into(),
            elements: vec![
                Element { id: 1, role: "entry".into(), name: "Message @Sam".into(), value: "On at 8, bringing the tank build".into(), focused: true, can_type: true, enabled: true, ..Default::default() },
                Element { id: 2, role: "push button".into(), name: "Delete message".into(), can_press: true, enabled: true, ..Default::default() },
                Element { id: 3, role: "push button".into(), name: "Emoji".into(), can_press: true, enabled: true, ..Default::default() },
                Element { id: 4, role: "push button".into(), name: "Sender list".into(), can_press: true, enabled: true, ..Default::default() },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn enter_in_a_message_box_asks_first_with_the_words() {
        let r = step_risk(&Step::Keys("Return".into()), &screen()).unwrap();
        assert_eq!(r.question, "Send this to Sam on Discord?");
        assert_eq!(r.detail, "On at 8, bringing the tank build");
        assert!(r.words && r.yes == "Send" && r.no == "Don't send");
        assert!(step_risk(&Step::Keys("shift+Return".into()), &screen()).is_none(), "a new line isn't a send");
    }

    #[test]
    fn risky_buttons_ask_and_plain_ones_dont() {
        assert_eq!(step_risk(&Step::Press(2), &screen()).unwrap().yes, "Delete");
        // a Hearth app's button where Firebox says the screen is (two screens side by side, from x = -1920)
        assert_eq!(share(0.0, 540.0, (-1920.0, 0.0, 3840.0, 1080.0)), (0.5, 0.5));
        assert!(step_risk(&Step::Press(3), &screen()).is_none());
        assert!(step_risk(&Step::Press(4), &screen()).is_none(), "\u{201c}Sender\u{201d} isn't \u{201c}send\u{201d}");
    }

    #[test]
    fn anything_pressed_in_settings_asks() {
        let s = Screen { app: "Hearth Settings".into(), elements: vec![Element { id: 1, name: "Night light".into(), can_press: true, enabled: true, ..Default::default() }], ..Default::default() };
        assert!(step_risk(&Step::Press(1), &s).unwrap().question.contains("Night light"));
    }

    #[test]
    fn password_boxes_are_never_typed_in() {
        let s = Screen { elements: vec![Element { id: 1, secret: true, can_type: true, focused: true, ..Default::default() }], ..Default::default() };
        assert!(type_into(&s, Some(1), "x").unwrap_err().contains("password"));
        assert!(type_into(&s, None, "x").unwrap_err().contains("password"));
    }
}
