//! Hearth › Hearth Pilot (red flag 24: its own section; the Settings board of docs/mockups/hearth-pilot, checklist
//! docs/mockups/checklists/hearth-pilot.md). Hearth Pilot is a Hearth Store app (red flag 15): without it the page
//! says so, with Get it. With it, every row is Hearth Pilot's own settings file (~/.config/nimbus/pilot.json, the
//! same one the app reads), read when the page opens and changed one key at a time through hearth_settings_io (merged,
//! atomic, a .bak: red flag 9); a missing key shows the app's own default. Opening the page writes nothing. What only
//! the app can do (the Claude account, getting the hearing models) opens the app on its Settings page.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{t, G};
use iced::widget::{row, Column, Space};
use iced::{Element, Length, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["hearth-pilot"];

/// Hearth Pilot's command: the Store's copy first, then ~/.local/bin (hearth-part path).
const FIND: &str = "h=\"$(/usr/libexec/hearth/hearth-part path hearth-pilot /usr/libexec/hearth/apps/hearth-pilot 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-pilot)\"; [ -x \"$h\" ] || exit 127; ";

fn pilot_cmd(args: &[&str]) -> Vec<String> {
    let mut v = vec!["sh".to_string(), "-c".into(), format!("{FIND}exec \"$h\" \"$@\""), "hearth-pilot".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

fn file() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    base.join("nimbus/pilot.json")
}

/// The settings as Hearth Pilot reads them (its defaults where a key is missing or not one it knows).
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    pub have: bool,
    pub speed: String,
    pub talk_key: bool,
    pub pad_chord: bool,
    pub hearing: String,
    pub say_done: bool,
    pub show_numbers: bool,
    pub quick_model: String,
    pub plan_model: String,
    pub games: bool,
    /// off unless turned on (a string isn't a yes)
    pub wake_word: bool,
}

pub fn from_json(v: &Value, have: bool) -> Now {
    let b = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
    let s = |k: &str, d: &str, ok: &[&str]| v.get(k).and_then(Value::as_str).filter(|x| ok.contains(x)).unwrap_or(d).to_string();
    Now {
        have,
        speed: s("speed", "balanced", &["careful", "balanced", "fastest"]),
        talk_key: b("talkKey", true),
        pad_chord: b("padChord", true),
        hearing: s("hearing", "accurate", &["quick", "accurate"]),
        say_done: b("sayDone", false),
        show_numbers: b("showNumbers", false),
        quick_model: s("quickModel", "haiku", &["haiku", "ithil", "chatgpt"]),
        plan_model: s("planModel", "opus", &["opus", "ithil", "chatgpt"]),
        games: b("games", true),
        wake_word: b("wakeWord", false),
    }
}

#[derive(Default)]
pub struct State {
    pub now: Option<Now>,
    pub said: String,
    pub busy: bool,
    /// the wake word was just changed: once it's saved, startup follows it (hearth-pilot wake-sync)
    pub wake: Option<bool>,
    /// the game brain as Hearth Pilot sees it now (hearth-pilot brain-state); None until it answers
    pub brain: Option<Value>,
    /// Get was pressed: NVIDIA's license is shown, with Agree and download
    pub brain_ask: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Now),
    Set(&'static str, Value),
    Done(run::Output),
    Synced(run::Output),
    Open,
    Get,
    /// the game brain (NVIDIA's NitroGen): its state, and Get, Agree, Not now, Cancel, Remove, Read the license
    Brain(run::Output),
    BrainGet,
    BrainAgree,
    BrainNo,
    BrainCancel,
    BrainRemove,
    BrainLicense,
    BrainDone(run::Output),
    Tick,
}

/// NitroGen's own page, where its license is (the same one Hearth Pilot opens)
const LICENSE_PAGE: &str = "https://huggingface.co/nvidia/NitroGen";

fn brain_state() -> Task<Msg> {
    Task::perform(run::spawn(pilot_cmd(&["brain-state"])), Msg::Brain)
}

/// The game brain's row: Downloaded with Remove, the download with Cancel, Get turned off with why, or Get.
pub fn brain_control(v: Option<&Value>, ask: bool) -> (&'static str, Option<Msg>, String) {
    let state = v.and_then(|v| v["state"].as_str()).unwrap_or("");
    let words = v.and_then(|v| v["words"].as_str()).unwrap_or("Looking…").to_string();
    match state {
        "ready" => ("Remove", Some(Msg::BrainRemove), words),
        "getting" => ("Cancel", Some(Msg::BrainCancel), words),
        "nocard" => ("Get", None, words),
        "broken" => ("Try again", (!ask).then_some(Msg::BrainGet), words),
        "not" => ("Get", (!ask).then_some(Msg::BrainGet), words),
        _ => ("Get", None, words),
    }
}

fn read() -> Now {
    let have = run::blocking(&["sh".to_string(), "-c".into(), format!("{FIND}exit 0")]).ok;
    from_json(&run::read_json(&file()), have)
}

fn reread() -> Task<Msg> {
    Task::perform(async { read() }, Msg::Read)
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.now = None;
    st.said.clear();
    st.brain_ask = false;
    Task::batch([reread(), brain_state()])
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Read(n) => {
            st.now = Some(n);
            st.busy = false;
        }
        Msg::Set(key, value) => {
            st.busy = true;
            st.wake = (key == "wakeWord").then(|| value.as_bool().unwrap_or(false));
            return Task::perform(run::spawn(sh.json_cmd(&file(), json!({ key: value }))), Msg::Done);
        }
        Msg::Done(o) => {
            st.said = if o.ok { String::new() } else { format!("That wasn't saved: {}", o.why()) };
            if let (true, Some(on)) = (o.ok, st.wake.take()) {
                return Task::batch([reread(), Task::perform(run::spawn(pilot_cmd(&["wake-sync", if on { "on" } else { "off" }])), Msg::Synced)]);
            }
            return reread();
        }
        Msg::Synced(o) => {
            if !o.ok {
                st.said = format!("Saved, but startup didn't follow it: {}", o.why());
            }
        }
        Msg::Open => {
            let c = pilot_cmd(&["settings"]);
            let _ = std::process::Command::new(&c[0]).args(&c[1..]).spawn();
        }
        Msg::Get => run::detached(&["hearth-store-app", "--app", "part-hearth-pilot"]),
        Msg::Brain(o) => {
            st.brain = match o.json() {
                Some(v) if o.ok => Some(v),
                // an older Hearth Pilot without the game brain: it says so, and Get stays off
                _ => Some(json!({"state": "old", "words": "Update Hearth Pilot from the Hearth Store to get the game brain"})),
            };
        }
        Msg::Tick => return brain_state(),
        Msg::BrainGet => st.brain_ask = true,
        Msg::BrainNo => st.brain_ask = false,
        Msg::BrainAgree => {
            st.brain_ask = false;
            return Task::perform(run::spawn(pilot_cmd(&["brain-start"])), Msg::BrainDone);
        }
        Msg::BrainCancel => return Task::perform(run::spawn(pilot_cmd(&["brain-cancel"])), Msg::BrainDone),
        Msg::BrainRemove => return Task::perform(run::spawn(pilot_cmd(&["brain-remove"])), Msg::BrainDone),
        Msg::BrainLicense => {
            if !run::blocking(&["xdg-open".to_string(), LICENSE_PAGE.to_string()]).ok {
                st.said = format!("No web browser opened. NVIDIA's license is at {LICENSE_PAGE}");
            }
        }
        Msg::BrainDone(o) => {
            st.said = if o.ok { String::new() } else { format!("The game brain didn't change: {}", o.why()) };
            return brain_state();
        }
    }
    Task::none()
}

fn two(p: &hearth_ui::Pal, key: &'static str, cur: &str, free: bool, opts: &[(&'static str, &'static str)]) -> Element<'static, Msg> {
    seg(p, opts.iter().map(|(v, l)| (l.to_string(), cur == *v, free.then(|| Msg::Set(key, json!(v))))).collect())
}

/// Side by side from this window width (logical pixels): each column then has room for a row's words beside its
/// choices. At 1280 (a 1920 screen at 150 %) the CI picture showed the words squeezed to a word a line, so one column.
pub fn two_columns(width: f32) -> bool {
    width >= 1500.0
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "hearth-pilot" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.pilot;
    let mut c = Column::new().spacing(6.0);
    let Some(now) = &st.now else {
        return Some(c.push(note(&p, "Reading Hearth Pilot's settings…", false)).into());
    };
    if !now.have {
        c = c.push(srow(
            &p,
            G::Store,
            "Hearth Pilot isn't on this PC",
            "Tell your PC what to do, by voice, and watch it do it. It plays games too. Get it from the Hearth Store.",
            button(&p, "Get it", hearth_ui::ui::Kind::Primary, Some(Msg::Get)),
        ));
        return Some(c.into());
    }
    let free = !st.busy;
    let sw = |on: bool, key: &'static str| switch(&p, on, free.then(|| Msg::Set(key, json!(!on))));
    // The board: talking on the left, its brain and games on the right, side by side when the window is wide
    // enough, one above the other when it isn't (red flag 16).
    let mut l = Column::new().spacing(6.0).width(Length::Fill);
    let mut r = Column::new().spacing(6.0).width(Length::Fill);
    l = l.push(note(&p, "Hold Super+Space anywhere and say what you want done. What you say is heard on this PC.", false));
    l = l.push(head(&p, "Talking to it"));
    l = l.push(srow(
        &p,
        G::Rocket,
        "Speed",
        "Balanced is the default. Careful waits longer between steps",
        seg(&p, [("careful", "Careful"), ("balanced", "Balanced"), ("fastest", "Fastest")].iter().map(|(v, l)| (l.to_string(), now.speed == *v, free.then(|| Msg::Set("speed", json!(v))))).collect()),
    ));
    l = l.push(srow(&p, G::Keyboard, "Talk with Super + Space", "Hold it while you talk. Off: Super + Space opens the launcher", sw(now.talk_key, "talkKey")));
    l = l.push(srow(&p, G::Pad, "On a controller", "Hold View + Guide to talk", sw(now.pad_chord, "padChord")));
    l = l.push(srow(&p, G::User, "Wake word", "Say \u{201c}Pilot\u{201d}, then what to do. Off by default: while it's on the microphone stays open, and what's heard stays on this PC", sw(now.wake_word, "wakeWord")));
    l = l.push(srow(&p, G::Sound, "Hearing", "Heard on this PC. Most accurate is the default", two(&p, "hearing", &now.hearing, free, &[("quick", "Quick"), ("accurate", "Most accurate")])));
    l = l.push(srow(&p, G::Sound, "Say a short \u{201c}done\u{201d} out loud", "When a job is finished", sw(now.say_done, "sayDone")));
    l = l.push(srow(&p, G::Grid, "Show what it reads on screen", "Green numbers over what it can press. Say \u{201c}press 12\u{201d}", sw(now.show_numbers, "showNumbers")));
    r = r.push(head(&p, "Its brain"));
    r = r.push(srow(&p, G::Cog, "Quick steps", "Ithil runs on this PC and can't look at pictures; ChatGPT uses your ChatGPT plan through Codex", two(&p, "quickModel", &now.quick_model, free, &[("haiku", "Claude Haiku 5.5"), ("chatgpt", "ChatGPT"), ("ithil", "Ithil (this PC)")])));
    r = r.push(srow(&p, G::Cog, "Plans for bigger jobs", "Claude's fast mode costs more per plan and answers sooner", two(&p, "planModel", &now.plan_model, free, &[("opus", "Claude Opus 5.5 (fast)"), ("chatgpt", "ChatGPT"), ("ithil", "Ithil (this PC)")])));
    r = r.push(link_row(&p, G::User, "Claude account and hearing downloads", "In Hearth Pilot's own Settings, where your key stays in your keyring", Msg::Open));
    r = r.push(head(&p, "Games"));
    r = r.push(srow(&p, G::Pad, "Play games", "Single-player only, turn by turn with Claude", sw(now.games, "games")));
    let (label, msg, words) = brain_control(st.brain.as_ref(), st.brain_ask);
    let ready = st.brain.as_ref().is_some_and(|v| v["state"] == "ready");
    let control: Element<'_, Msg> = if ready {
        row![sec_chip(&p, "Downloaded \u{2713}", true), button(&p, label, hearth_ui::ui::Kind::Normal, msg)].spacing(8.0).align_y(iced::Center).into()
    } else {
        button(&p, label, if label == "Get" { hearth_ui::ui::Kind::Primary } else { hearth_ui::ui::Kind::Normal }, msg)
    };
    r = r.push(srow(&p, G::Pad, "Game brain", format!("NVIDIA's model for real time play, downloaded to this PC for your own use (about 5 GB with what runs it). {words}"), control));
    if let Some(f) = st.brain.as_ref().and_then(|v| v["frac"].as_f64()) {
        r = r.push(bar_of(&p, f, 1.0));
    }
    if st.brain_ask {
        r = r.push(note(&p, "NitroGen is NVIDIA's, under the NVIDIA License: you may use it for non-commercial purposes only (playing and trying things on your own PC), and it may not be sold or used in a paid product. Hearth Pilot downloads it from NVIDIA's page on Hugging Face and its code from NVIDIA's GitHub, checks every file, and keeps it all in your own folder.", false));
        r = r.push(row![
            button(&p, "Agree and download", hearth_ui::ui::Kind::Primary, Some(Msg::BrainAgree)),
            button(&p, "Read the license", hearth_ui::ui::Kind::Normal, Some(Msg::BrainLicense)),
            button(&p, "Not now", hearth_ui::ui::Kind::Normal, Some(Msg::BrainNo))
        ]
        .spacing(8.0));
    }
    r = r.push(srow(&p, G::Shield, "Always ask before", "Sending, deleting for good, buying, passwords, system settings, installing: always on", Space::new().into()));
    if !st.said.is_empty() {
        r = r.push(row![t(st.said.clone(), sz(13.0), p.danger)]);
    }
    if two_columns(a.sh.width) {
        Some(c.push(row![l, r].spacing(28.0)).into())
    } else {
        Some(c.push(l).push(r).into())
    }
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(_st: &mut State) -> bool {
    false
}

pub fn subscription(st: &State) -> Subscription<Msg> {
    // only while a download runs, to show how far it is (no timer at rest: red flag 19)
    if st.brain.as_ref().is_some_and(|v| v["state"] == "getting") {
        return iced::time::every(std::time::Duration::from_secs(1)).map(|_| Msg::Tick);
    }
    Subscription::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pilots_own_command_and_file() {
        let c = pilot_cmd(&["settings"]);
        assert!(c[2].contains("hearth-part path hearth-pilot") && c[2].contains(".local/bin"));
        assert_eq!(c.last().map(String::as_str), Some("settings"));
        assert!(file().ends_with("nimbus/pilot.json"));
    }
    #[test]
    fn missing_or_odd_keys_show_the_apps_own_defaults() {
        let d = from_json(&json!({}), true);
        assert_eq!((d.speed.as_str(), d.hearing.as_str(), d.talk_key, d.show_numbers, d.games), ("balanced", "accurate", true, false, true));
        assert!(!d.wake_word, "the wake word is off unless turned on");
        assert!(!from_json(&json!({"wakeWord": "yes"}), true).wake_word);
        assert!(from_json(&json!({"wakeWord": true}), true).wake_word);
        let odd = from_json(&json!({"speed": "warp", "hearing": 3, "talkKey": false}), true);
        assert_eq!((odd.speed.as_str(), odd.hearing.as_str(), odd.talk_key), ("balanced", "accurate", false));
    }

    #[test]
    fn side_by_side_only_when_it_fits() {
        // the board's two columns on a wide window, one above the other on a handheld or at 200 % (red flag 16)
        assert!(two_columns(1600.0));
        assert!(two_columns(1536.0));
        assert!(!two_columns(1280.0));
        assert!(!two_columns(960.0));
        assert!(!two_columns(0.0));
    }

    #[test]
    fn game_brain_row_in_every_state() {
        let st = |s: &str| json!({"state": s, "words": "w"});
        assert!(matches!(brain_control(Some(&st("ready")), false), ("Remove", Some(Msg::BrainRemove), _)));
        assert!(matches!(brain_control(Some(&st("getting")), false), ("Cancel", Some(Msg::BrainCancel), _)));
        assert!(matches!(brain_control(Some(&st("not")), false), ("Get", Some(Msg::BrainGet), _)));
        // while the license shows, Get waits for Agree
        assert!(matches!(brain_control(Some(&st("not")), true), ("Get", None, _)));
        // no card it can run on, an older Hearth Pilot, or still looking: Get is off, and the line says why
        assert!(matches!(brain_control(Some(&st("nocard")), false), ("Get", None, _)));
        assert!(matches!(brain_control(Some(&st("old")), false), ("Get", None, _)));
        assert!(matches!(brain_control(None, false), ("Get", None, _)));
        assert!(matches!(brain_control(Some(&st("broken")), false), ("Try again", Some(Msg::BrainGet), _)));
    }
}
