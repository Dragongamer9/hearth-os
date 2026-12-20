//! Hearth Pilot's settings (Settings › Hearth › Hearth Pilot, and the app's own Settings page): one file,
//! ~/.config/nimbus/pilot.json, read through settings_file (a damaged one comes back from its .bak) and written key by
//! key (merge-on-write, atomic, a .bak: red flag 9). A key that isn't there is the mockup's default; nothing is ever
//! written just because it was read.

use hearth_oss_kit_a as k;
use serde_json::{json, Map, Value};

pub const APP: &str = "pilot";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    /// asks before more than it must, and shows each step before doing it
    Careful,
    Balanced,
    /// does whole plans in one go, at full speed
    Fastest,
}

impl Speed {
    pub fn key(self) -> &'static str {
        match self {
            Speed::Careful => "careful",
            Speed::Balanced => "balanced",
            Speed::Fastest => "fastest",
        }
    }
    pub fn from(s: &str) -> Speed {
        match s {
            "careful" => Speed::Careful,
            "fastest" => Speed::Fastest,
            _ => Speed::Balanced,
        }
    }
    /// The pause between two actions in one go, so the person can follow it (and stop it).
    pub fn gap_ms(self) -> u64 {
        match self {
            Speed::Careful => 450,
            Speed::Balanced => 120,
            Speed::Fastest => 25,
        }
    }
    /// How many times it may look again and carry on before it stops and says where it got to.
    pub fn turns(self) -> usize {
        match self {
            Speed::Careful => 6,
            Speed::Balanced => 10,
            Speed::Fastest => 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub speed: Speed,
    /// Super+Space starts listening (hold it while you talk)
    pub talk_key: bool,
    /// "Hey Pilot" (off by default: it means listening all the time)
    pub wake_word: bool,
    /// View + Guide on a controller
    pub pad_chord: bool,
    /// "quick" (whisper tiny.en) or "accurate" (whisper base.en)
    pub hearing: String,
    /// says "done" out loud when a job is finished
    pub say_done: bool,
    /// the green numbers over what it can press
    pub show_numbers: bool,
    /// "haiku" (Claude Haiku 5.5) or "ithil" (on this PC)
    pub quick_model: String,
    /// "opus" (Claude Opus 5.5, fast) or "ithil"
    pub plan_model: String,
    /// may it play games (single-player only, whatever this says)
    pub games: bool,
    /// the real-time game brain (a download; off until set up)
    pub game_brain: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            speed: Speed::Balanced,
            talk_key: true,
            wake_word: false,
            pad_chord: true,
            hearing: "accurate".into(),
            say_done: false,
            show_numbers: false,
            quick_model: "haiku".into(),
            plan_model: "opus".into(),
            games: true,
            game_brain: false,
        }
    }
}

fn b(v: &Value, key: &str, d: bool) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(d)
}
fn s(v: &Value, key: &str, d: &str, allowed: &[&str]) -> String {
    v.get(key).and_then(Value::as_str).filter(|x| allowed.contains(x)).unwrap_or(d).to_string()
}

pub fn from_json(v: &Value) -> Prefs {
    let d = Prefs::default();
    Prefs {
        speed: Speed::from(v.get("speed").and_then(Value::as_str).unwrap_or("balanced")),
        talk_key: b(v, "talkKey", d.talk_key),
        wake_word: b(v, "wakeWord", d.wake_word),
        pad_chord: b(v, "padChord", d.pad_chord),
        hearing: s(v, "hearing", "accurate", &["quick", "accurate"]),
        say_done: b(v, "sayDone", d.say_done),
        show_numbers: b(v, "showNumbers", d.show_numbers),
        quick_model: s(v, "quickModel", "haiku", &["haiku", "ithil", "chatgpt"]),
        plan_model: s(v, "planModel", "opus", &["opus", "ithil", "chatgpt"]),
        games: b(v, "games", d.games),
        game_brain: b(v, "gameBrain", d.game_brain),
    }
}

pub fn to_json(p: &Prefs) -> Value {
    json!({
        "speed": p.speed.key(), "talkKey": p.talk_key, "wakeWord": p.wake_word, "padChord": p.pad_chord,
        "hearing": p.hearing, "sayDone": p.say_done, "showNumbers": p.show_numbers, "quickModel": p.quick_model,
        "planModel": p.plan_model, "games": p.games, "gameBrain": p.game_brain,
    })
}

pub fn load() -> Prefs {
    from_json(&k::read_settings(APP))
}

/// Saves one setting (only that key: everything else on disk stays as it is).
pub fn set(key: &str, value: Value) -> Result<(), String> {
    if !to_json(&Prefs::default()).get(key).is_some() {
        return Err(format!("Hearth Pilot has no setting called {key}"));
    }
    let mut m = Map::new();
    m.insert(key.to_string(), value);
    k::save_settings(APP, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_wrong_values_are_the_mockups_defaults() {
        assert_eq!(from_json(&json!({})), Prefs::default());
        let p = from_json(&json!({"speed": "fastest", "hearing": "loud", "quickModel": "gpt", "wakeWord": "yes", "sayDone": true}));
        assert_eq!(p.speed, Speed::Fastest);
        assert_eq!(p.hearing, "accurate", "an unknown value isn't used");
        assert_eq!(p.quick_model, "haiku");
        assert!(!p.wake_word, "a string isn't a yes");
        assert!(p.say_done);
        assert_eq!(from_json(&to_json(&p)), p, "what's written reads back the same");
        // ChatGPT can be either brain, the same as Claude (the owner, Dec 20, 2026)
        let g = from_json(&json!({"quickModel": "chatgpt", "planModel": "chatgpt"}));
        assert_eq!((g.quick_model.as_str(), g.plan_model.as_str()), ("chatgpt", "chatgpt"));
    }

    #[test]
    fn only_known_settings_are_written() {
        assert!(set("explode", json!(true)).unwrap_err().contains("no setting"));
    }

    #[test]
    fn slower_speeds_pause_longer_and_look_less_often() {
        assert!(Speed::Careful.gap_ms() > Speed::Balanced.gap_ms() && Speed::Balanced.gap_ms() > Speed::Fastest.gap_ms());
        assert!(Speed::Careful.turns() < Speed::Fastest.turns());
    }
}
