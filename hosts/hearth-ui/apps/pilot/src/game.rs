//! Games (boards "Playing" and "Games"): the person's games with how well Hearth Pilot can play each, the way it plays
//! each one, and the turn-by-turn player (a picture of the game → the coach picks the next moves → the virtual
//! controller presses them). Online games against other people are never played, whatever a setting says.

use crate::pad::{self, Pad, State};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Well,
    Roughly,
    Wont,
}

impl Level {
    pub fn words(self) -> &'static str {
        match self {
            Level::Well => "Plays well",
            Level::Roughly => "Plays roughly",
            Level::Wont => "Won't play",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    TurnByTurn,
    RealTime,
    Repeat,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::TurnByTurn => "turns",
            Mode::RealTime => "realtime",
            Mode::Repeat => "repeat",
        }
    }
    pub fn from(s: &str) -> Mode {
        match s {
            "realtime" => Mode::RealTime,
            "repeat" => Mode::Repeat,
            _ => Mode::TurnByTurn,
        }
    }
    pub fn words(self) -> &'static str {
        match self {
            Mode::TurnByTurn => "Turn by turn",
            Mode::RealTime => "Real time",
            Mode::Repeat => "Repeat a move",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    /// Steam's app number, or "lichess"
    pub id: String,
    pub name: String,
    pub level: Level,
    pub why: String,
    pub mode: Mode,
    pub moves: usize,
    /// The game's own picture from Steam's library cache (board "Games"), if Steam has one on this PC.
    pub picture: Option<std::path::PathBuf>,
}

/// Played against other people online: never (cheating there hurts real people, and it can get an account banned).
const ONLINE: [&str; 24] = [
    "counter-strike", "valorant", "dota", "league of legends", "fortnite", "apex legends", "overwatch", "call of duty", "pubg",
    "rainbow six", "rocket league", "marvel rivals", "deadlock", "team fortress", "warframe", "destiny", "the finals",
    "dead by daylight", "rust", "escape from tarkov", "hunt: showdown", "naraka", "battlefield", "halo infinite",
];
/// Games that wait for you: it reads the screen and thinks between moves.
const TURNS: [&str; 18] = [
    "chess", "lichess", "balatro", "slay the spire", "solitaire", "civilization", "xcom", "iron horizon", "into the breach",
    "hearthstone", "inscryption", "monster train", "baba is you", "stardew", "football manager", "crusader kings",
    "europa universalis", "darkest dungeon",
];
/// Steam's own tools that sit in the library like games.
const NOT_GAMES: [&str; 6] = ["proton", "steam linux runtime", "steamworks common", "redistributable", "steamvr", "soundtrack"];

/// How well it can play a game, and why, from its name.
pub fn level_of(name: &str) -> (Level, String) {
    let l = name.to_lowercase();
    if ONLINE.iter().any(|g| l.contains(g)) {
        return (Level::Wont, "It's played online against other people. Hearth Pilot only plays on your own.".into());
    }
    if TURNS.iter().any(|g| l.contains(g)) {
        return (Level::Well, "It waits for each move, so there's time to look and think.".into());
    }
    (Level::Roughly, "It moves in real time. Turn by turn it's slow; saved moves replay exactly.".into())
}

fn modes_file() -> std::path::PathBuf {
    crate::voice::home().join("games.json")
}

pub fn set_mode(id: &str, mode: Mode) -> Result<(), String> {
    let f = modes_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    hearth_ui::settings_file::update_json(&f, |m| {
        m.insert(id.to_string(), json!({"mode": mode.key()}));
    })
    .map(|_| ())
    .map_err(|e| format!("couldn't save that: {e}"))
}

/// The games on this PC (Steam's libraries) and Lichess in the browser, with levels, modes and saved moves.
pub fn list() -> Vec<Game> {
    let roots = hearth_helper::steam::roots();
    let libs = hearth_helper::steam::libraries(&roots);
    let mut names: Vec<(String, String)> = hearth_helper::steam::games(&libs)
        .into_iter()
        .filter(|g| !NOT_GAMES.iter().any(|n| g.name.to_lowercase().contains(n)))
        .map(|g| (g.app.to_string(), g.name))
        .collect();
    names.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    names.dedup_by(|a, b| a.0 == b.0);
    names.insert(0, ("lichess".into(), "Chess on Lichess (in the browser)".into()));
    let modes = hearth_ui::settings_file::read_json(&modes_file());
    let moves = pad::load_moves();
    let ready = matches!(crate::nitro::have(), crate::nitro::Have::Ready(_));
    names
        .into_iter()
        .map(|(id, name)| {
            let (level, why) = level_of(&name);
            let mode = modes.get(&id).and_then(|v| v["mode"].as_str()).map(Mode::from).unwrap_or(default_mode(level, ready));
            let n = moves.iter().filter(|m| m.game == id).count();
            let picture = picture(&roots, &id);
            Game { id, name, level, why, mode, moves: n, picture }
        })
        .collect()
}

/// How a game plays until you pick (board "Games"): a real-time game it plays roughly goes real time, with the coach,
/// once the game brain is on this PC; everything else goes turn by turn.
pub fn default_mode(level: Level, brain_ready: bool) -> Mode {
    if level == Level::Roughly && brain_ready {
        Mode::RealTime
    } else {
        Mode::TurnByTurn
    }
}

/// A game's picture in Steam's library cache: the tall cover first, then the wide header, in both of the layouts
/// Steam has used (`librarycache/<id>/...` and `librarycache/<id>_...`). None for Lichess or when Steam has none.
pub fn picture(roots: &[std::path::PathBuf], id: &str) -> Option<std::path::PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let names = ["library_600x900.jpg", "library_600x900_2x.jpg", "header.jpg", "library_hero.jpg"];
    roots.iter().find_map(|r| {
        let cache = r.join("appcache/librarycache");
        names.iter().flat_map(|n| [cache.join(id).join(n), cache.join(format!("{id}_{n}"))]).find(|p| p.is_file())
    })
}

/// The game a spoken name means ("play Balatro", "chess"): the closest name on this PC.
pub fn find<'a>(games: &'a [Game], said: &str) -> Option<&'a Game> {
    let s = said.to_lowercase();
    let s = s.trim().trim_start_matches("play ").trim_start_matches("a game of ").trim();
    if s.is_empty() {
        return None;
    }
    games.iter().find(|g| g.name.to_lowercase() == s).or_else(|| games.iter().find(|g| g.name.to_lowercase().contains(s))).or_else(|| {
        let words: Vec<&str> = s.split_whitespace().filter(|w| w.len() > 2).collect();
        games.iter().max_by_key(|g| words.iter().filter(|w| g.name.to_lowercase().contains(*w)).count()).filter(|g| words.iter().any(|w| g.name.to_lowercase().contains(w)))
    })
}

/// What the HUD shows while it plays.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Live {
    pub game: String,
    pub goal: String,
    pub mode: String,
    pub level: String,
    pub started: i64,
    pub say: String,
    pub pad: State,
    pub turns: u32,
    pub cost: f64,
    /// The game brain's line on the panel: where it runs and how fast, or why it isn't used.
    pub brain: String,
}

/// Starts the game (Steam's own way) if it isn't the window in front already.
pub fn start(g: &Game) -> Result<(), String> {
    if g.id == "lichess" {
        return std::process::Command::new("xdg-open").arg("https://lichess.org/").envs(hearth_helper::tools::session::env()).spawn().map(|_| ()).map_err(|_| "No browser could be opened.".into());
    }
    let (_, front) = crate::act::windows();
    if front.to_lowercase().contains(&g.name.to_lowercase()) {
        return Ok(());
    }
    std::process::Command::new("steam").arg(format!("steam://rungameid/{}", g.id)).envs(hearth_helper::tools::session::env()).spawn().map(|_| ()).map_err(|_| "Steam isn't installed, so the game can't be started.".into())
}

/// Presses one move: a chord on the virtual controller, or keys.
fn press(pad: &mut Option<Pad>, chord: &str, keys: &str, ms: u64, live: &mut Live, show: &dyn Fn(&Live)) -> Result<(), String> {
    if !chord.is_empty() {
        let s = pad::read_chord(chord)?;
        let p = pad.as_mut().ok_or("The virtual controller isn't there, so controller moves can't be made.")?;
        p.put(&s);
        live.pad = s;
        show(live);
        std::thread::sleep(Duration::from_millis(ms));
        p.release();
        live.pad = State::default();
        show(live);
    } else {
        crate::act::keys(keys)?;
        std::thread::sleep(Duration::from_millis(ms.min(400)));
    }
    Ok(())
}

/// Plays until the goal is met, `stop` is set (you said stop, or took over), or half an hour passes. Returns what
/// happened in a few words.
pub fn play(g: &Game, goal: &str, stop: &AtomicBool, show: &dyn Fn(&Live)) -> Result<(String, Live), String> {
    if g.level == Level::Wont {
        return Err(format!("Hearth Pilot doesn't play {}: {}", g.name, g.why));
    }
    let mut live = Live { game: g.name.clone(), goal: goal.into(), mode: g.mode.words().into(), level: g.level.words().into(), started: hearth_ui::time::now(), ..Default::default() };
    let mut pad = Pad::open().ok();
    if g.mode == Mode::RealTime {
        return real_time(g, goal, stop, show, live, pad);
    }
    if g.mode == Mode::Repeat {
        let moves = pad::load_moves();
        let m = moves.iter().find(|m| m.game == g.id).ok_or_else(|| format!("No moves are saved for {} yet. Teach it one first.", g.name))?;
        let p = pad.as_mut().ok_or("The virtual controller couldn't be made on this PC.")?;
        live.say = format!("Repeating \u{201c}{}\u{201d}", m.name);
        show(&live);
        pad::replay(p, m, 1, stop, &|s| {
            let mut l = live.clone();
            l.pad = *s;
            show(&l);
        });
        return Ok((format!("Repeated \u{201c}{}\u{201d}", m.name), live));
    }
    live.brain = match crate::nitro::have() {
        crate::nitro::Have::Ready(_) => "Downloaded; this game plays turn by turn".into(),
        other => other.words(),
    };
    start(g)?;
    let began = Instant::now();
    let mut recent: Vec<String> = Vec::new();
    while !stop.load(Ordering::SeqCst) && began.elapsed() < Duration::from_secs(30 * 60) {
        let (data, kind, _, _) = crate::act::look()?;
        let t = crate::brain::game_turn(goal, &g.name, &recent.join(", "), (&data, kind))?;
        live.turns += 1;
        live.cost += t.cost;
        live.say = t.say.clone();
        show(&live);
        if t.done {
            return Ok((if t.say.is_empty() { "Done".into() } else { t.say }, live));
        }
        for (chord, keys, ms) in &t.moves {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            press(&mut pad, chord, keys, *ms, &mut live, show)?;
            recent.push(if chord.is_empty() { keys.clone() } else { chord.clone() });
        }
        let n = recent.len();
        if n > 12 {
            recent.drain(..n - 12);
        }
        // let the game catch up before the next look
        std::thread::sleep(Duration::from_millis(500));
    }
    if let Some(p) = pad.as_mut() {
        p.release();
    }
    Ok((if stop.load(Ordering::SeqCst) { "You took over".into() } else { "Stopped after half an hour".into() }, live))
}

/// What the planner thread hands the controller: the moves planned from the newest look, and when that look was taken.
type Latest = std::sync::Mutex<Option<(Instant, Vec<State>)>>;

/// Plays in real time with the game brain (nitro.rs) on the graphics card: one thread looks at the game and plans the
/// next moves as fast as the card allows, the controller presses the newest plan's move for each moment 30 times a
/// second, and the coach (if Claude is signed in) looks every few seconds to say what's happening and whether the
/// goal is met. Stops when you say stop, take over, the goal is met or half an hour passes.
fn real_time(g: &Game, goal: &str, stop: &AtomicBool, show: &dyn Fn(&Live), mut live: Live, pad: Option<Pad>) -> Result<(String, Live), String> {
    use crate::nitro;
    let mut pad = pad.ok_or("The virtual controller couldn't be made on this PC, so real-time play can't press anything.")?;
    match nitro::have() {
        nitro::Have::Ready(_) => {}
        nitro::Have::NotDownloaded => return Err("Real-time play needs the game brain. Get it in Settings \u{203a} Game brain.".into()),
        other => return Err(other.words()),
    }
    start(g)?;
    live.brain = "Loading the game brain onto the graphics card".into();
    live.say = "Getting ready".into();
    show(&live);
    let eyes = nitro::Eyes::new()?;
    let mut brain = nitro::Brain::start("auto")?;
    let card = brain.card.clone();
    let latest: Latest = std::sync::Mutex::new(None);
    let looks = std::sync::atomic::AtomicU32::new(0);
    let done = AtomicBool::new(false);
    let why: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    let coach: std::sync::Mutex<(String, bool, f64, u32)> = std::sync::Mutex::new((String::new(), false, 0.0, 0));
    let quit = || stop.load(Ordering::SeqCst) || done.load(Ordering::SeqCst);
    let began = Instant::now();
    std::thread::scope(|sc| {
        // the eyes and the brain: look, plan, repeat
        sc.spawn(|| {
            while !quit() {
                let at = Instant::now();
                match eyes.look().and_then(|pic| brain.plan(&pic)) {
                    Ok(plan) => {
                        *latest.lock().unwrap() = Some((at, plan.moves));
                        looks.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(e) => {
                        *why.lock().unwrap() = Some(e);
                        done.store(true, Ordering::SeqCst);
                    }
                }
            }
        });
        // the coach: what's happening, and whether the goal is met (it doesn't press anything)
        sc.spawn(|| {
            let mut last = Instant::now() - Duration::from_secs(60);
            while !quit() {
                if last.elapsed() < Duration::from_secs(5) {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                last = Instant::now();
                let Ok((data, kind, _, _)) = crate::act::look() else { continue };
                match crate::brain::game_turn(goal, &g.name, "real time, the game brain is pressing", (&data, kind)) {
                    Ok(t) => {
                        let mut c = coach.lock().unwrap();
                        c.0 = t.say;
                        c.2 += t.cost;
                        c.3 += 1;
                        if t.done {
                            c.1 = true;
                            done.store(true, Ordering::SeqCst);
                        }
                    }
                    // not signed in, or offline: it plays on without a coach
                    Err(_) => return,
                }
            }
        });
        // the controller: 30 times a second, the move planned for this moment
        let tick = Duration::from_millis(1000 / 30);
        let (mut pressed, mut second, mut looks_then) = (0u32, Instant::now(), 0u32);
        while !quit() && began.elapsed() < Duration::from_secs(30 * 60) {
            let now = Instant::now();
            let m = latest.lock().unwrap().as_ref().and_then(|(at, moves)| nitro::move_at(*at, now, moves));
            match m {
                Some(s) => {
                    pad.put(&s);
                    live.pad = s;
                    pressed += 1;
                }
                None => {
                    pad.release();
                    live.pad = State::default();
                }
            }
            if second.elapsed() >= Duration::from_secs(1) {
                let secs = second.elapsed().as_secs_f64();
                let l = looks.load(Ordering::SeqCst);
                live.brain = nitro::speed_words(&card, pressed as f64 / secs, (l - looks_then) as f64 / secs);
                live.turns = l;
                let c = coach.lock().unwrap();
                live.cost = c.2;
                live.say = if c.0.is_empty() { "Playing".into() } else { c.0.clone() };
                drop(c);
                show(&live);
                (pressed, second, looks_then) = (0, Instant::now(), l);
            }
            std::thread::sleep(tick.saturating_sub(now.elapsed()));
        }
        done.store(true, Ordering::SeqCst);
    });
    pad.release();
    live.pad = State::default();
    if let Some(e) = why.lock().unwrap().take() {
        return Err(e);
    }
    let c = coach.lock().unwrap();
    live.cost = c.2;
    Ok((
        if stop.load(Ordering::SeqCst) {
            "You took over".into()
        } else if c.1 {
            if c.0.is_empty() { "Done".into() } else { c.0.clone() }
        } else {
            "Stopped after half an hour".into()
        },
        live,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_games_are_never_played() {
        assert_eq!(level_of("Counter-Strike 2").0, Level::Wont);
        assert_eq!(level_of("Balatro").0, Level::Well);
        assert_eq!(level_of("Hollow Knight").0, Level::Roughly);
    }

    #[test]
    fn pictures_come_from_steams_library_cache_in_either_layout() {
        let d = std::env::temp_dir().join(format!("pilot-pic-{}", std::process::id()));
        let cache = d.join("appcache/librarycache");
        std::fs::create_dir_all(cache.join("620")).unwrap();
        std::fs::write(cache.join("620/header.jpg"), b"x").unwrap();
        std::fs::write(cache.join("2379780_library_600x900.jpg"), b"x").unwrap();
        let roots = vec![d.clone()];
        assert_eq!(picture(&roots, "620"), Some(cache.join("620/header.jpg")));
        assert_eq!(picture(&roots, "2379780"), Some(cache.join("2379780_library_600x900.jpg")));
        assert_eq!(picture(&roots, "lichess"), None);
        assert_eq!(picture(&roots, "999"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn spoken_names_find_the_game() {
        let g = |id: &str, name: &str| Game { id: id.into(), name: name.into(), level: Level::Well, why: String::new(), mode: Mode::TurnByTurn, moves: 0, picture: None };
        let games = vec![g("lichess", "Chess on Lichess (in the browser)"), g("2379780", "Balatro"), g("646570", "Slay the Spire")];
        assert_eq!(find(&games, "play balatro").map(|g| g.id.as_str()), Some("2379780"));
        assert_eq!(find(&games, "chess").map(|g| g.id.as_str()), Some("lichess"));
        assert_eq!(find(&games, "the spire").map(|g| g.id.as_str()), Some("646570"));
        assert_eq!(find(&games, "minecraft"), None);
        assert_eq!(Mode::from("nonsense"), Mode::TurnByTurn);
        // board "Games": rough real-time games go real time once the game brain is here, the rest turn by turn
        assert_eq!(default_mode(Level::Roughly, true), Mode::RealTime);
        assert_eq!(default_mode(Level::Roughly, false), Mode::TurnByTurn);
        assert_eq!(default_mode(Level::Well, true), Mode::TurnByTurn);
    }

    #[test]
    fn lists_keep_out_steams_tools() {
        assert!(NOT_GAMES.iter().any(|n| "Proton 9.0".to_lowercase().contains(n)));
        assert_eq!(serde_json::to_string(&Value::from(Mode::RealTime.key())).unwrap(), "\"realtime\"");
    }
}
