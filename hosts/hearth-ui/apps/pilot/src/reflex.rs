//! Reflexes: what Hearth Pilot does with no AI at all, in a fraction of a second (board "Home": "61% done with no
//! AI"). A short, plain request that means exactly one thing ("open Files", "scroll down", "press 12", "type hello",
//! "close this window") is matched here, word for word; anything else, or anything that could mean two things, goes
//! to Claude. A reflex never sends, deletes, buys or signs in: those words are never matched here, so they always
//! reach the planner, which asks you first.

#[derive(Debug, Clone, PartialEq)]
pub enum Reflex {
    Open(String),
    /// close, minimize, maximize or restore the window in front
    Window(&'static str),
    SwitchTo(String),
    Scroll(&'static str, u32),
    Type(String),
    Keys(String),
    /// the numbered control on the screen ("press 12")
    PressNumber(usize),
    /// a control by its name ("click Install"); only used when exactly one control has that name
    PressNamed(String),
    Volume(&'static str),
    Stop,
    Undo,
    Again,
    ShowNumbers(bool),
}

impl Reflex {
    /// Safe to do on your first words, before you let go of the talk key (the owner, Dec 16, 2026: start early, safe
    /// steps only): it opens, switches, scrolls, turns the volume a step or moves the window in front, all undone in a
    /// moment. Closing, typing, keys, pressing, stop, undo and again wait until you let go, so half a sentence never
    /// does them (and sending, deleting and buying are never reflexes at all).
    pub fn early_ok(&self) -> bool {
        matches!(
            self,
            Reflex::Open(_) | Reflex::SwitchTo(_) | Reflex::Scroll(..) | Reflex::Volume("up" | "down") | Reflex::ShowNumbers(_) | Reflex::Window("minimize" | "maximize" | "restore")
        )
    }

    /// In words, for the steps list and Today.
    pub fn words(&self) -> String {
        match self {
            Reflex::Open(a) => format!("Opened {a}"),
            Reflex::Window(w) => format!("{} the window in front", cap(w)),
            Reflex::SwitchTo(a) => format!("Switched to {a}"),
            Reflex::Scroll(d, n) => format!("Scrolled {d}{}", if *n > 5 { " a lot" } else { "" }),
            Reflex::Type(t) => format!("Typed \u{201c}{}\u{201d}", short(t)),
            Reflex::Keys(k) => format!("Pressed {k}"),
            Reflex::PressNumber(n) => format!("Pressed {n}"),
            Reflex::PressNamed(n) => format!("Pressed {n}"),
            Reflex::Volume(v) => format!("Volume {v}"),
            Reflex::Stop => "Stopped".into(),
            Reflex::Undo => "Took back the last job".into(),
            Reflex::Again => "Did it again".into(),
            Reflex::ShowNumbers(on) => if *on { "Showed the numbers".into() } else { "Hid the numbers".into() },
        }
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn short(t: &str) -> String {
    let s: String = t.chars().take(40).collect();
    if t.chars().count() > 40 { format!("{s}…") } else { s }
}

/// Words that mean the job is more than a reflex, wherever they are: Claude plans it, and asks you first.
const NEVER: [&str; 22] = [
    "send", "post", "delete", "remove", "erase", "buy", "pay", "order", "purchase", "checkout", "sign in", "log in",
    "password", "install", "uninstall", "and then", " then ", " and ", "email", "message", "reply", "share",
];

fn number_word(w: &str) -> Option<usize> {
    if let Ok(n) = w.parse::<usize>() {
        return (1..=999).contains(&n).then_some(n);
    }
    const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    ONES.iter().position(|x| *x == w).filter(|n| *n > 0)
}

/// Lower case, no punctuation at the ends, single spaces, "please" and "hey pilot" left off.
pub fn tidy(said: &str) -> String {
    let mut t: String = said.trim().to_lowercase().chars().map(|c| if c == '\u{2019}' { '\'' } else { c }).collect();
    t = t.trim_matches(|c: char| ".!?,;: ".contains(c)).to_string();
    for lead in ["hey pilot", "ok pilot", "okay pilot", "pilot", "please", "can you", "could you"] {
        if let Some(r) = t.strip_prefix(lead) {
            if r.is_empty() || r.starts_with(' ') || r.starts_with(',') {
                t = r.trim_start_matches([' ', ',']).to_string();
            }
        }
    }
    for tail in [" please", " for me", " now"] {
        if let Some(r) = t.strip_suffix(tail) {
            t = r.to_string();
        }
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What's left to do once `early` (a tidied request, done while you talked) is done, given everything you said:
/// None when that step was the whole request; the rest, in your own words, when you went on ("open Firefox and look
/// up the weather"); everything you said when it turned into something else ("open steam settings"), since the early
/// step can be undone and the rest still needs doing.
pub fn after_early(early: &str, said: &str) -> Option<String> {
    let said = said.trim();
    if tidy(said) == early {
        return None;
    }
    let words: Vec<&str> = said.split_whitespace().collect();
    for k in 1..words.len() {
        if tidy(&words[..k].join(" ")) != early {
            continue;
        }
        let mut rest: Vec<&str> = words[k..].to_vec();
        let lead = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        if rest.first().map(|w| lead(w) == "and").unwrap_or(false) {
            rest.remove(0);
            if rest.first().map(|w| lead(w) == "then").unwrap_or(false) {
                rest.remove(0);
            }
        } else if rest.first().map(|w| lead(w) == "then").unwrap_or(false) {
            rest.remove(0);
        } else if !words[k - 1].ends_with([',', '.', ';']) {
            break; // "open steam settings": not the same request
        }
        let rest = rest.join(" ");
        let rest = rest.trim_matches(|c: char| " ,.;".contains(c));
        return if rest.is_empty() { None } else { Some(rest.to_string()) };
    }
    Some(said.to_string())
}

/// The reflex for what was said, or None (Claude's job).
pub fn parse(said: &str) -> Option<Reflex> {
    let original = said.trim();
    let t = tidy(said);
    if t.is_empty() {
        return None;
    }
    match t.as_str() {
        "stop" | "stop it" | "cancel" | "never mind" | "nevermind" => return Some(Reflex::Stop),
        "undo" | "undo that" | "take that back" => return Some(Reflex::Undo),
        "do it again" | "again" | "do that again" | "repeat that" => return Some(Reflex::Again),
        "show numbers" | "show the numbers" => return Some(Reflex::ShowNumbers(true)),
        "hide numbers" | "hide the numbers" => return Some(Reflex::ShowNumbers(false)),
        "close this" | "close this window" | "close the window" | "close it" => return Some(Reflex::Window("close")),
        "minimize this" | "minimize the window" | "minimize it" | "minimize" => return Some(Reflex::Window("minimize")),
        "maximize this" | "maximize the window" | "maximize it" | "maximize" | "make it full screen" => return Some(Reflex::Window("maximize")),
        "restore this" | "restore the window" => return Some(Reflex::Window("restore")),
        "volume up" | "turn it up" | "louder" => return Some(Reflex::Volume("up")),
        "volume down" | "turn it down" | "quieter" => return Some(Reflex::Volume("down")),
        "mute" | "mute it" | "mute the sound" => return Some(Reflex::Volume("mute")),
        "go back" | "back" => return Some(Reflex::Keys("alt+Left".into())),
        "new tab" => return Some(Reflex::Keys("ctrl+t".into())),
        "close tab" | "close this tab" => return Some(Reflex::Keys("ctrl+w".into())),
        "copy" | "copy that" => return Some(Reflex::Keys("ctrl+c".into())),
        "paste" | "paste it" => return Some(Reflex::Keys("ctrl+v".into())),
        "select all" => return Some(Reflex::Keys("ctrl+a".into())),
        "save" | "save it" | "save this" => return Some(Reflex::Keys("ctrl+s".into())),
        "refresh" | "reload" => return Some(Reflex::Keys("F5".into())),
        "enter" | "press enter" | "hit enter" => return Some(Reflex::Keys("Enter".into())),
        "escape" | "press escape" => return Some(Reflex::Keys("Esc".into())),
        "tab" | "press tab" => return Some(Reflex::Keys("Tab".into())),
        _ => {}
    }
    // typing keeps the words exactly as said (after "type"), so it's matched before anything else is looked at
    for lead in ["type ", "write "] {
        if t.starts_with(lead) {
            let at = original.to_lowercase().find(lead.trim()).map(|i| i + lead.trim().len())?;
            if original.to_lowercase().len() != original.len() || !original.is_char_boundary(at) {
                return None;
            }
            let text = original[at..].trim().trim_start_matches([':', ',']).trim();
            let text = text.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(text);
            if text.is_empty() || text.len() > 500 {
                return None;
            }
            return Some(Reflex::Type(text.to_string()));
        }
    }
    if NEVER.iter().any(|w| format!(" {t} ").contains(&format!(" {} ", w.trim())) || t.contains(w)) {
        return None;
    }
    let words: Vec<&str> = t.split(' ').collect();
    for (lead, dir) in [("scroll down", "down"), ("scroll up", "up"), ("scroll left", "left"), ("scroll right", "right"), ("page down", "down"), ("page up", "up")] {
        if let Some(rest) = t.strip_prefix(lead) {
            let n = match rest.trim() {
                "" => 5,
                "a little" | "a bit" => 2,
                "a lot" | "more" => 12,
                _ => return None,
            };
            return Some(Reflex::Scroll(dir, n));
        }
    }
    if words.len() == 2 && ["press", "click", "tap", "choose", "pick", "select"].contains(&words[0]) {
        if let Some(n) = number_word(words[1]) {
            return Some(Reflex::PressNumber(n));
        }
    }
    if words.len() == 3 && ["press", "click", "tap"].contains(&words[0]) && words[1] == "number" {
        if let Some(n) = number_word(words[2]) {
            return Some(Reflex::PressNumber(n));
        }
    }
    if ["press", "click", "tap"].contains(&words[0]) && words.len() >= 2 && words.len() <= 4 {
        let name = words[1..].join(" ");
        let name = name.trim_start_matches("the ").trim_end_matches(" button").trim().to_string();
        if !name.is_empty() && !["on", "it", "that", "this", "there", "here"].contains(&name.as_str()) {
            return Some(Reflex::PressNamed(name));
        }
    }
    for lead in ["open ", "launch ", "start "] {
        if let Some(a) = t.strip_prefix(lead) {
            let a = a.trim_start_matches("up ").trim_start_matches("the ").trim_end_matches(" app").trim();
            if !a.is_empty() && a.split(' ').count() <= 4 {
                return Some(Reflex::Open(a.to_string()));
            }
        }
    }
    for lead in ["switch to ", "go to ", "show me ", "bring up "] {
        if let Some(a) = t.strip_prefix(lead) {
            let a = a.trim_start_matches("the ").trim_end_matches(" window").trim();
            if !a.is_empty() && a.split(' ').count() <= 4 {
                return Some(Reflex::SwitchTo(a.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_steps_start_before_you_let_go() {
        for ok in ["open firefox", "switch to steam", "scroll down", "volume up", "maximize", "show numbers"] {
            assert!(parse(ok).unwrap().early_ok(), "{ok}");
        }
        for wait in ["close this window", "type hello", "save", "paste", "press 12", "stop", "undo", "do it again", "mute", "close tab"] {
            assert!(!parse(wait).map(|r| r.early_ok()).unwrap_or(false), "{wait}");
        }
        // sending, deleting and buying are never reflexes, so never early either
        for never in ["delete it", "send it", "buy it"] {
            assert!(parse(never).is_none(), "{never}");
        }
    }

    #[test]
    fn what_is_left_after_the_early_step() {
        assert_eq!(after_early("open firefox", "Open Firefox."), None);
        assert_eq!(after_early("open firefox", "please open Firefox"), None);
        assert_eq!(after_early("open firefox", "Open Firefox and look up the Weather"), Some("look up the Weather".into()));
        assert_eq!(after_early("open firefox", "open firefox and then go to YouTube"), Some("go to YouTube".into()));
        assert_eq!(after_early("open firefox", "open firefox, then search cats"), Some("search cats".into()));
        assert_eq!(after_early("open steam", "open steam settings"), Some("open steam settings".into()));
        assert_eq!(after_early("open steam", "no wait, open Files"), Some("no wait, open Files".into()));
    }

    #[test]
    fn plain_requests_are_reflexes() {
        assert_eq!(parse("Open Files."), Some(Reflex::Open("files".into())));
        assert_eq!(parse("Hey Pilot, open the Hearth Store app please"), Some(Reflex::Open("hearth store".into())));
        assert_eq!(parse("scroll down"), Some(Reflex::Scroll("down", 5)));
        assert_eq!(parse("scroll up a little"), Some(Reflex::Scroll("up", 2)));
        assert_eq!(parse("press 12"), Some(Reflex::PressNumber(12)));
        assert_eq!(parse("click number seven"), Some(Reflex::PressNumber(7)));
        assert_eq!(parse("tap three"), Some(Reflex::PressNumber(3)));
        assert_eq!(parse("click the Settings button"), Some(Reflex::PressNamed("settings".into())));
        assert_eq!(parse("close this window"), Some(Reflex::Window("close")));
        assert_eq!(parse("switch to Steam"), Some(Reflex::SwitchTo("steam".into())));
        assert_eq!(parse("go back"), Some(Reflex::Keys("alt+Left".into())));
        assert_eq!(parse("Stop!"), Some(Reflex::Stop));
        assert_eq!(parse("do it again"), Some(Reflex::Again));
    }

    #[test]
    fn typing_keeps_the_words_as_said() {
        assert_eq!(parse("Type Hello, Sam!"), Some(Reflex::Type("Hello, Sam!".into())));
        assert_eq!(parse("type \"see you at 3\""), Some(Reflex::Type("see you at 3".into())));
        assert_eq!(parse("type"), None);
    }

    #[test]
    fn anything_that_sends_deletes_buys_or_signs_in_goes_to_the_planner() {
        for s in ["click send", "press delete", "click buy now", "press sign in", "open my email and reply to Sam", "open Files and then make a folder", "click pay", "click the Install button"] {
            assert_eq!(parse(s), None, "{s} must not be a reflex");
        }
    }

    #[test]
    fn longer_or_unclear_requests_go_to_the_planner() {
        for s in ["make a folder called December clips and move today's recordings into it", "what's on my screen", "press on", "scroll down until you see the settings", "open"] {
            assert_eq!(parse(s), None, "{s}");
        }
    }
}
