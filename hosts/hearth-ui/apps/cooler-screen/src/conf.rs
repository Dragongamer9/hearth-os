//! The person's choices: ~/.config/nimbus/cooler-screen.json, written only through settings_file.rs (merged, atomic,
//! a .bak, never defaults over a file that failed to read: red flag 9). Opening the app writes nothing; a key that
//! isn't there reads as its default. Temperatures are kept in °C (what the sensors say) and shown in °F or °C.

use serde_json::{json, Map, Value};

/// The faces, in the boards' order (board 1).
pub const FACES: &[(&str, &str, &str)] = &[
    ("temps", "Temperatures", "CPU, GPU, coolant, fans and pump"),
    ("clock", "Clock", "The time, the date, the weather outside"),
    ("picture", "Your picture or GIF", "Pick a picture"),
    ("music", "Now playing", "Only while music plays"),
    ("ithil", "Ithil", "Her room, and what she says"),
    ("game", "While you play", "Takes over while a game runs"),
];

/// What a big ring can show (board 3).
pub const RINGS: &[(&str, &str)] = &[("cpu.temp", "CPU temperature"), ("gpu.temp", "GPU temperature"), ("coolant", "Coolant temperature"), ("cpu.use", "CPU load"), ("gpu.use", "GPU load")];
/// What can go along the bottom (board 3).
pub const BOTTOM: &[(&str, &str, &str)] = &[
    ("coolant", "Coolant temperature", "From the cooler itself"),
    ("fans", "Fan speed", "Your radiator fans, in RPM"),
    ("pump", "Pump speed", "In RPM"),
    ("cpu.use", "CPU load", ""),
    ("drive", "Drive temperature", "Your fastest drive"),
];
/// What While you play shows (board 4).
pub const GAME: &[(&str, &str)] = &[("fps", "Frames a second"), ("gpu.temp", "GPU temperature"), ("gpu.use", "GPU load"), ("cpu.use", "CPU load"), ("vram", "Graphics memory"), ("played", "How long you've played")];
/// How long each face stays (board 2).
pub const STAYS: &[u64] = &[5, 10, 15, 30, 60];
/// What Ithil does in her room (the Ithil room boards, docs/mockups/cooler-screen-ithil): "auto" goes by her day.
pub const DOINGS: &[(&str, &str)] = &[("auto", "Her day (what Hearth AI says, else the time of day)"), ("tea", "Tea by the window"), ("desk", "At her desk"), ("paint", "At the easel"), ("read", "Reading by the fire"), ("sleep", "Asleep in her chair")];
/// How long her words stay in the bubble over her room (0: never).
pub const BUBBLES: &[u64] = &[10, 15, 30, 60, 0];

#[derive(Debug, Clone, PartialEq)]
pub struct Conf {
    /// The faces taking turns, in order (While you play isn't one: it takes over).
    pub order: Vec<String>,
    /// Faces turned off.
    pub off: Vec<String>,
    pub stay: u64,
    pub ring_left: String,
    pub ring_right: String,
    pub bottom: Vec<String>,
    pub unit_f: bool,
    pub game: bool,
    pub game_show: Vec<String>,
    pub warn: bool,
    /// °C
    pub cpu_hot: f64,
    pub gpu_hot: f64,
    pub coolant_hot: f64,
    pub notify: bool,
    /// 10–100 %
    pub brightness: u32,
    /// upright | upside-down
    pub rotate: String,
    pub night: bool,
    pub night_from: u32,
    pub night_to: u32,
    pub night_pct: u32,
    pub off_locked: bool,
    /// Turn off with the other screens when the PC is idle ("offIdle"): off unless you turn it on, so the screen keeps
    /// showing while Settings › Power turns the others off (hearth-screen-power; chris-hearth, Dec 17).
    pub off_idle: bool,
    /// Show the cooler screen in Game Mode ("gameMode"): on unless you turn it off (board 4: Game Mode's games on the
    /// cooler's screen). Steam's Game Mode then starts with Hearth's gamescope, which leases the cooler's screen to its
    /// helper (nimbus-session's cooler block, hosts/gamescope-hearth); read by the session when Game Mode starts.
    pub game_mode: bool,
    /// Your picture or GIF (a path), if one was picked.
    pub picture: String,
    /// On: the service is made and runs (the app's first switch).
    pub on: bool,
    /// Ithil: her look (orange | black), the style (real | anime), her room shown always, what she does there
    /// (auto or one of DOINGS), and how long her words stay in the bubble (seconds, 0: never).
    pub ithil_look: String,
    pub ithil_style: String,
    pub ithil_room: bool,
    pub ithil_doing: String,
    pub ithil_bubble: u64,
}

impl Default for Conf {
    fn default() -> Conf {
        Conf::from(&Value::Null)
    }
}

fn strs(v: &Value, k: &str, d: &[&str]) -> Vec<String> {
    match v.get(k).and_then(|x| x.as_array()) {
        Some(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        None => d.iter().map(|s| s.to_string()).collect(),
    }
}
fn num(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(|x| x.as_f64()).unwrap_or(d)
}
fn yes(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}
fn word(v: &Value, k: &str, d: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or(d).to_string()
}

/// One of `opts` (the first when the file says something else).
fn pick_word(v: &Value, k: &str, opts: &[&str]) -> String {
    let w = word(v, k, opts[0]);
    if opts.contains(&w.as_str()) {
        w
    } else {
        opts[0].to_string()
    }
}

impl Conf {
    pub fn from(v: &Value) -> Conf {
        let mut order = strs(v, "faces", &["temps", "clock", "picture", "music", "ithil"]);
        // a face this version knows but the file doesn't list goes at the end (turned on)
        order.retain(|f| FACES.iter().any(|(id, _, _)| *id == f.as_str()) && f != "game");
        for (id, _, _) in FACES {
            if *id != "game" && !order.iter().any(|f| f.as_str() == *id) {
                order.push(id.to_string());
            }
        }
        Conf {
            order,
            off: strs(v, "off", &[]),
            stay: num(v, "stay", 10.0).clamp(3.0, 600.0) as u64,
            ring_left: word(v, "ringLeft", "cpu.temp"),
            ring_right: word(v, "ringRight", "gpu.temp"),
            bottom: strs(v, "bottom", &["coolant", "fans", "pump"]),
            unit_f: word(v, "unit", "F") != "C",
            game: yes(v, "game", true),
            game_show: strs(v, "gameShow", &["fps", "gpu.temp", "gpu.use", "cpu.use", "vram", "played"]),
            warn: yes(v, "warn", true),
            cpu_hot: num(v, "cpuHot", 85.0),
            gpu_hot: num(v, "gpuHot", 80.0),
            coolant_hot: num(v, "coolantHot", 40.0),
            notify: yes(v, "notify", true),
            brightness: num(v, "brightness", 70.0).clamp(10.0, 100.0) as u32,
            rotate: word(v, "rotate", "upright"),
            night: yes(v, "night", true),
            night_from: num(v, "nightFrom", 22.0).clamp(0.0, 23.0) as u32,
            night_to: num(v, "nightTo", 7.0).clamp(0.0, 23.0) as u32,
            night_pct: num(v, "nightPct", 20.0).clamp(5.0, 100.0) as u32,
            off_locked: yes(v, "offLocked", true),
            off_idle: yes(v, "offIdle", false),
            game_mode: yes(v, "gameMode", true),
            picture: word(v, "picture", ""),
            on: yes(v, "on", false),
            ithil_look: pick_word(v, "ithilLook", &["orange", "black"]),
            ithil_style: pick_word(v, "ithilStyle", &["real", "anime"]),
            ithil_room: yes(v, "ithilRoom", true),
            ithil_doing: pick_word(v, "ithilDoing", &DOINGS.iter().map(|d| d.0).collect::<Vec<_>>()),
            ithil_bubble: num(v, "ithilBubble", 15.0).clamp(0.0, 600.0) as u64,
        }
    }

    pub fn load() -> Conf {
        Conf::from(&hearth_oss_kit_a::read_settings(crate::APP))
    }

    /// Is this face one of those taking turns?
    pub fn face_on(&self, id: &str) -> bool {
        !self.off.iter().any(|f| f == id)
    }

    /// The brightness now (the night's while Dim at night is on and it's night), 10–100.
    pub fn brightness_at(&self, hour: u32) -> u32 {
        if self.night && in_window(hour, self.night_from, self.night_to) {
            self.night_pct.min(self.brightness)
        } else {
            self.brightness
        }
    }
}

/// Is `hour` in from..to (which may cross midnight: 22..7)?
pub fn in_window(hour: u32, from: u32, to: u32) -> bool {
    if from == to {
        return false;
    }
    if from < to {
        hour >= from && hour < to
    } else {
        hour >= from || hour < to
    }
}

/// "10 PM"
pub fn hour_words(h: u32) -> String {
    match h % 24 {
        0 => "12 AM".into(),
        12 => "12 PM".into(),
        h if h < 12 => format!("{h} AM"),
        h => format!("{} PM", h - 12),
    }
}

/// Saves these keys only (every other key stays as it is on disk).
pub fn save(keys: Value) -> Result<(), String> {
    let m: Map<String, Value> = keys.as_object().cloned().unwrap_or_default();
    hearth_oss_kit_a::save_settings(crate::APP, m)
}

/// A list with one item put in or taken out (the faces turned off, what's along the bottom).
pub fn toggled(list: &[String], id: &str) -> Value {
    let mut l: Vec<String> = list.to_vec();
    if let Some(i) = l.iter().position(|x| x == id) {
        l.remove(i);
    } else {
        l.push(id.to_string());
    }
    json!(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_saved_reads_as_the_boards_choices() {
        let c = Conf::default();
        assert_eq!(c.order, vec!["temps", "clock", "picture", "music", "ithil"]);
        assert_eq!((c.stay, c.unit_f, c.brightness), (10, true, 70));
        assert_eq!((c.ring_left.as_str(), c.ring_right.as_str()), ("cpu.temp", "gpu.temp"));
        assert_eq!(c.bottom, vec!["coolant", "fans", "pump"]);
        assert_eq!(crate::temp_in(c.cpu_hot, true).round(), 185.0, "board 5: CPU hot at 185°F");
        assert_eq!(crate::temp_in(c.gpu_hot, true).round(), 176.0);
        assert_eq!(crate::temp_in(c.coolant_hot, true).round(), 104.0);
        assert!(!c.on, "off until you turn it on");
        assert!(!c.off_idle, "stays on while the other screens sleep, unless you choose");
        assert!(Conf::from(&json!({"offIdle": true})).off_idle);
        assert!(c.game_mode, "board 4: Game Mode's games show on the cooler's screen unless you turn it off");
        assert!(!Conf::from(&json!({"gameMode": false})).game_mode);
        // the Ithil room boards: orange, realistic, her room on, her day, words for 15 seconds
        assert_eq!((c.ithil_look.as_str(), c.ithil_style.as_str(), c.ithil_room, c.ithil_doing.as_str(), c.ithil_bubble), ("orange", "real", true, "auto", 15));
    }

    #[test]
    fn ithil_choices_read_back_and_unknown_words_fall_back() {
        let c = Conf::from(&json!({"ithilLook": "black", "ithilStyle": "anime", "ithilRoom": false, "ithilDoing": "read", "ithilBubble": 0}));
        assert_eq!((c.ithil_look.as_str(), c.ithil_style.as_str(), c.ithil_room, c.ithil_doing.as_str(), c.ithil_bubble), ("black", "anime", false, "read", 0));
        let c = Conf::from(&json!({"ithilLook": "green", "ithilStyle": 3, "ithilDoing": "dance"}));
        assert_eq!((c.ithil_look.as_str(), c.ithil_style.as_str(), c.ithil_doing.as_str()), ("orange", "real", "auto"));
    }

    #[test]
    fn a_file_from_before_keeps_its_order_and_gains_new_faces() {
        let c = Conf::from(&json!({"faces": ["clock", "temps", "nope"], "off": ["music"], "unit": "C"}));
        assert_eq!(c.order, vec!["clock", "temps", "picture", "music", "ithil"]);
        assert!(!c.face_on("music") && c.face_on("clock"));
        assert!(!c.unit_f);
    }

    #[test]
    fn dim_at_night_crosses_midnight() {
        let c = Conf::default();
        assert_eq!(c.brightness_at(23), 20);
        assert_eq!(c.brightness_at(3), 20);
        assert_eq!(c.brightness_at(7), 70);
        assert_eq!(c.brightness_at(15), 70);
        assert!(!in_window(5, 9, 9));
        assert_eq!(hour_words(22), "10 PM");
        assert_eq!(hour_words(0), "12 AM");
    }

    #[test]
    fn toggling_a_list() {
        assert_eq!(toggled(&["a".into(), "b".into()], "a"), json!(["b"]));
        assert_eq!(toggled(&["b".into()], "a"), json!(["b", "a"]));
    }
}
