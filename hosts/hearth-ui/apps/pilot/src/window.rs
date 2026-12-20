//! The app window (boards "The app", "Games" and "Settings"): what you did today with Undo and Replay, what to do
//! again, this week's numbers, your games with how well it plays each, and every setting. Everything is read from
//! the files when the window opens and again when one changes (red flag 18); opening it writes nothing.

use crate::game::{self, Level, Mode};
use crate::history::{self, Job};
use crate::link::{self, Cmd};
use crate::pad;
use crate::prefs::{self, Prefs, Speed};
use crate::nitro::{self, Have};
use crate::{brain, voice};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag, E};
use hearth_ui::app::{self, win};
use hearth_ui::ui::TitleMsgs;
use iced::widget::{column, container, row, scrollable, text_input, Column, Row};
use iced::{Element, Length, Subscription, Task};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub const APP: &str = "pilot";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Games,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Theme,
    Refresh,
    Tick,
    Go(Page),
    Talk,
    Typed(String),
    DoTyped,
    Do(String),
    /// put back the files a job moved, exactly (by the job's time)
    UndoFiles(i64),
    Set(&'static str, Value),
    KeyOpen,
    KeyText(String),
    KeySave,
    KeyRemove,
    GetEngine,
    GetModel(String),
    Mode(String, Mode),
    /// Settings › Game brain: Get (shows what NVIDIA's license allows first), Agree and download, Not now, Cancel,
    /// Remove, and the license itself
    BrainGet,
    BrainAgree,
    BrainNo,
    BrainCancel,
    BrainRemove,
    BrainLicense,
    Why(String),
    Play(String),
    Teach(String),
    Drag,
    Max,
    Min,
    WClose,
    Resize(iced::window::Direction),
}

/// A move being taught: what the person's controller does, until Stop.
struct Teaching {
    game: String,
    rec: Arc<Mutex<pad::Recorder>>,
    quit: Arc<std::sync::atomic::AtomicBool>,
}

pub struct App {
    pub describe: hearth_ui::describe::Describe,
    pub p: hearth_ui::Pal,
    page: Page,
    prefs: Prefs,
    /// None: the history couldn't be read (said, never shown as empty, never written over)
    jobs: Option<Vec<Job>>,
    games: Vec<game::Game>,
    signed_in: Option<&'static str>,
    key: Option<String>,
    typed: String,
    said: String,
    getting: Option<String>,
    got_err: Arc<Mutex<Option<String>>>,
    teaching: Option<Teaching>,
    bar_ok: bool,
    /// the game brain as it stands, checked live (nitro.rs)
    brain: Have,
    /// the license summary is showing, waiting for Agree and download
    brain_ask: bool,
}

fn read(a: &mut App) {
    a.prefs = prefs::load();
    a.jobs = history::load().ok();
    a.signed_in = brain::credential().map(|(_, w)| w);
    a.brain = nitro::have();
    if a.page == Page::Games {
        a.games = game::list();
    }
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let page = match std::env::args().nth(1).as_deref() {
            Some("settings") => Page::Settings,
            Some("games") => Page::Games,
            _ => Page::Home,
        };
        let mut a = App {
            describe: hearth_ui::describe::Describe::new(APP, "Hearth Pilot"),
            p: hearth_ui::theme::load(),
            page,
            prefs: Prefs::default(),
            jobs: Some(Vec::new()),
            games: Vec::new(),
            signed_in: None,
            key: None,
            typed: String::new(),
            said: String::new(),
            getting: None,
            got_err: Arc::new(Mutex::new(None)),
            teaching: None,
            bar_ok: true,
            brain: Have::NotDownloaded,
            brain_ask: false,
        };
        read(&mut a);
        if page == Page::Games {
            a.games = game::list();
        }
        (a, Task::none())
    }
}

fn send(c: Cmd, a: &mut App) {
    match link::send(&c) {
        Ok(()) => a.bar_ok = true,
        Err(e) => {
            a.bar_ok = false;
            a.said = e;
        }
    }
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => return a.describe.update(dm).map(Msg::Describe),
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Refresh => read(a),
        Msg::Tick => {
            let was_getting = matches!(a.brain, Have::Getting(..));
            a.brain = nitro::have();
            if was_getting && !matches!(a.brain, Have::Getting(..)) {
                a.said = match &a.brain {
                    Have::Ready(_) => "The game brain is ready. Pick Real time for a game on the Games page.".into(),
                    other => other.words(),
                };
                a.games = game::list();
            }
            if let Some(e) = a.got_err.lock().ok().and_then(|mut g| g.take()) {
                a.said = e;
                a.getting = None;
            }
            if let Some(g) = a.getting.clone() {
                let done = if g == "engine" { !voice::engine_progress().0 && voice::engine().is_some() } else { voice::have_model(&g).is_some() };
                let failed = g == "engine" && !voice::engine_progress().0 && !voice::engine_progress().2.is_empty();
                if done || failed {
                    a.getting = None;
                    a.said = if failed { voice::engine_progress().2 } else { "Hearing is ready.".into() };
                }
            }
        }
        Msg::Go(p) => {
            a.page = p;
            a.said.clear();
            if p == Page::Games {
                a.games = game::list();
            }
        }
        Msg::Talk => send(Cmd::Talk, a),
        Msg::Typed(t) => a.typed = t,
        Msg::DoTyped => {
            let t = std::mem::take(&mut a.typed);
            if !t.trim().is_empty() {
                send(Cmd::Do(t), a);
            }
        }
        Msg::Do(t) => send(Cmd::Do(t), a),
        Msg::UndoFiles(at) => {
            a.said = history::undo_files(at).unwrap_or_else(|e| e);
            read(a);
        }
        Msg::Set(key, v) => {
            a.said = match prefs::set(key, v) {
                Ok(()) => String::new(),
                Err(e) => e,
            };
            a.prefs = prefs::load();
            if key == "wakeWord" && a.said.is_empty() {
                // startup follows it, and the bar starts listening now
                a.said = match crate::wake::sync(Some(a.prefs.wake_word)) {
                    Ok(()) if a.prefs.wake_word => "Listening for \u{201c}Pilot\u{201d}. Say \u{201c}Pilot, open Steam\u{201d}, or \u{201c}Pilot\u{201d} and then what to do.".into(),
                    Ok(()) => "The wake word is off: the microphone is only open while you talk.".into(),
                    Err(e) => e,
                };
            }
            if key == "showNumbers" {
                let on = a.prefs.show_numbers;
                send(Cmd::Numbers(on), a);
            }
        }
        Msg::KeyOpen => a.key = Some(String::new()),
        Msg::KeyText(t) => a.key = Some(t),
        Msg::KeySave => {
            if let Some(k) = a.key.take() {
                a.said = match brain::keep_key(&k) {
                    Ok(()) => "Kept in your keyring. Hearth Pilot uses Claude now.".into(),
                    Err(e) => {
                        a.key = Some(String::new());
                        e
                    }
                };
                read(a);
            }
        }
        Msg::KeyRemove => {
            a.said = match brain::keep_key("") {
                Ok(()) => "The key was taken out of your keyring.".into(),
                Err(e) => e,
            };
            a.key = None;
            read(a);
        }
        Msg::GetEngine => match voice::get_engine() {
            Ok(()) => a.getting = Some("engine".into()),
            Err(e) => a.said = e,
        },
        Msg::GetModel(h) => {
            a.getting = Some(h.clone());
            let err = a.got_err.clone();
            std::thread::spawn(move || {
                if let Err(e) = voice::get_model(&h) {
                    if let Ok(mut g) = err.lock() {
                        *g = Some(e);
                    }
                }
            });
        }
        Msg::Mode(id, mode) => {
            a.said = game::set_mode(&id, mode).err().unwrap_or_default();
            a.games = game::list();
        }
        Msg::Why(why) => a.said = why,
        Msg::BrainGet => a.brain_ask = true,
        Msg::BrainNo => a.brain_ask = false,
        Msg::BrainAgree => {
            a.brain_ask = false;
            a.said = nitro::start_get().err().unwrap_or_default();
            a.brain = nitro::have();
        }
        Msg::BrainCancel => {
            nitro::cancel();
            a.brain = nitro::have();
            a.said = "The download stopped. What's downloaded of the model is kept, so Get carries on from there.".into();
        }
        Msg::BrainRemove => {
            a.said = match nitro::remove() {
                Ok(()) => "The game brain was removed from this PC.".into(),
                Err(e) => e,
            };
            a.brain = nitro::have();
            a.games = game::list();
        }
        Msg::BrainLicense => {
            if std::process::Command::new("xdg-open").arg(nitro::LICENSE_PAGE).spawn().is_err() {
                a.said = format!("No browser could be opened. NVIDIA's license is at {}", nitro::LICENSE_PAGE);
            }
        }
        Msg::Play(name) => send(Cmd::Play(name), a),
        Msg::Teach(id) => match a.teaching.take() {
            Some(t) => {
                t.quit.store(true, std::sync::atomic::Ordering::SeqCst);
                let frames = t.rec.lock().map(|r| r.frames.clone()).unwrap_or_default();
                if frames.is_empty() {
                    a.said = "Nothing was pressed, so no move was saved.".into();
                } else {
                    let n = pad::load_moves().iter().filter(|m| m.game == t.game).count() + 1;
                    let mv = pad::Move { name: format!("Move {n}"), game: t.game.clone(), frames };
                    a.said = match pad::save_move(&mv) {
                        Ok(()) => format!("Saved \u{201c}{}\u{201d}. Pick Repeat a move to play it.", mv.name),
                        Err(e) => e,
                    };
                }
                a.games = game::list();
            }
            None => {
                if pad::controllers().is_empty() {
                    a.said = "No controller is connected. Connect one, then teach it the move.".into();
                } else {
                    let rec = Arc::new(Mutex::new(pad::Recorder::default()));
                    let quit = Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let r2 = rec.clone();
                    pad::watch(quit.clone(), Arc::new(move |_n, t| {
                        if let Ok(mut r) = r2.lock() {
                            r.take(t);
                        }
                    }));
                    a.teaching = Some(Teaching { game: id, rec, quit });
                    a.said = "Do the move on your controller now, then press Stop teaching.".into();
                }
            }
        },
        Msg::Drag => return win::drag(),
        Msg::Max => return win::toggle_maximize(),
        Msg::Min => return win::minimize(),
        Msg::WClose => return win::close(),
        Msg::Resize(d) => return win::resize(d),
    }
    Task::none()
}

fn home(a: &App) -> E<'_, Msg> {
    let p = &a.p;
    let speed = |s: Speed, label: &str| (label.to_string(), a.prefs.speed == s, Msg::Set("speed", json!(s.key())));
    let top = row![
        column![k::h1(p, "Hearth Pilot"), row![k::mu(p, "Hold", 13.0), keycap("Super"), k::mu(p, "+", 13.0), keycap("Space"), k::mu(p, "anywhere to talk", 13.0)].spacing(5.0).align_y(iced::Center)].spacing(4.0).width(Length::Fill),
        k::seg(p, vec![speed(Speed::Careful, "Careful"), speed(Speed::Balanced, "Balanced"), speed(Speed::Fastest, "Fastest")]),
        k::chip(p, "\u{2699} Settings", Ch::Plain, Sz::Md, Some(Msg::Go(Page::Settings))),
    ]
    .spacing(12.0)
    .align_y(iced::Center);
    let ask = row![
        k::chip(p, "\u{1f399} Talk", Ch::Acc, Sz::Lg, Some(Msg::Talk)),
        k::input(p, "or type what you want done", &a.typed, Msg::Typed).on_submit(Msg::DoTyped).width(Length::Fill),
        k::chip(p, "Do it", Ch::Plain, Sz::Lg, (!a.typed.trim().is_empty()).then_some(Msg::DoTyped)),
    ]
    .spacing(8.0)
    .align_y(iced::Center);
    let mut today = Column::new().spacing(8.0).push(k::h2(p, "Today"));
    let today_is = hearth_ui::time::day(hearth_ui::time::now());
    match &a.jobs {
        None => today = today.push(k::mu(p, "What Hearth Pilot did couldn't be read (the history file is damaged). It's left as it is.", 12.0)),
        Some(jobs) => {
            let list: Vec<&Job> = jobs.iter().filter(|j| hearth_ui::time::day(j.at) == today_is).take(12).collect();
            if list.is_empty() {
                today = today.push(k::mu(p, "Nothing yet today. Hold Super+Space and say what you want done.", 12.0));
            }
            for j in list {
                let action: E<'_, Msg> = if j.undone {
                    k::tag(p, "Put back \u{2713}", Tag::Ok)
                } else if !j.moved.moves.is_empty() {
                    // its files go back exactly, with no AI
                    k::chip(p, "\u{21a9} Undo", Ch::Plain, Sz::Sm, Some(Msg::UndoFiles(j.at)))
                } else if j.no_ai || j.outcome != "finished" {
                    k::chip(p, "\u{25b6} Replay", Ch::Plain, Sz::Sm, Some(Msg::Do(j.asked.clone())))
                } else {
                    k::chip(p, "\u{21a9} Undo", Ch::Plain, Sz::Sm, Some(Msg::Do(format!("Undo this: {}", j.did))))
                };
                let left = column![k::tx(p, j.did.clone(), 13.0), k::mu(p, history::detail(j), 11.0)].spacing(2.0).width(Length::Fill);
                today = today.push(k::card_fit(p, row![container(k::mu(p, hearth_ui::time::clock(j.at), 12.0)).width(Length::Fixed(70.0)), left, action].spacing(10.0).align_y(iced::Center)));
            }
        }
    }
    let jobs = a.jobs.clone().unwrap_or_default();
    let mut again = Column::new().spacing(6.0).push(k::h2(p, "Do it again"));
    let list = history::again(&jobs);
    if list.is_empty() {
        again = again.push(k::mu(p, "What you ask for more than once shows here.", 12.0));
    }
    for asked in list {
        again = again.push(row![k::tx(p, format!("\u{201c}{asked}\u{201d}"), 13.0), k::fill(), k::chip(p, "\u{25b6}", Ch::Plain, Sz::Sm, Some(Msg::Do(asked.clone())))].spacing(8.0).align_y(iced::Center));
    }
    let (done, no_ai, cost) = history::week(&jobs, hearth_ui::time::now());
    // board "Home": three big numbers side by side, each with its words under it
    let big = |n: String, words: &'static str| column![hearth_ui::ui::tb(n, 26.0, p.text), k::mu(p, words, 11.0)].spacing(0.0);
    let week = column![
        k::h2(p, "This week"),
        row![big(done.to_string(), "things done"), big(format!("{no_ai}%"), "with no AI at all"), big(format!("${cost:.2}"), "Claude used")].spacing(18.0),
        k::mu(p, "Claude's API is paid per use, separate from your Claude plan.", 11.0),
    ]
    .spacing(6.0);
    let side = column![k::card_fit(p, again), k::card_fit(p, week)].spacing(12.0).width(Length::Fixed(320.0));
    column![top, ask, row![container(today).width(Length::Fill), side].spacing(16.0)].spacing(16.0).into()
}

fn games(a: &App) -> E<'_, Msg> {
    let p = &a.p;
    let mut c = Column::new().spacing(10.0).push(k::h1(p, "Games")).push(k::mu(p, "Say \u{201c}play Balatro\u{201d}, or press Play. It plays on its own only: never online against other people.", 13.0));
    // board "Games": what each level means, in one line under the title
    c = c.push(
        row![
            k::tag(p, Level::Well.words(), Tag::Ok),
            k::mu(p, "cards, chess, puzzles, strategy turns, menus", 11.0),
            k::tag(p, Level::Roughly.words(), Tag::Warn),
            k::mu(p, "real-time single-player, like a beginner", 11.0),
            k::tag(p, Level::Wont.words(), Tag::Bad),
            k::mu(p, "online with other people", 11.0),
        ]
        .spacing(8.0)
        .align_y(iced::Center),
    );
    if !a.prefs.games {
        c = c.push(k::card_fit(p, row![k::tx(p, "Playing games is off.", 13.0), k::fill(), k::chip(p, "Turn on", Ch::Acc, Sz::Md, Some(Msg::Set("games", json!(true))))].align_y(iced::Center)));
    }
    if a.games.len() <= 1 {
        c = c.push(k::mu(p, "No Steam games were found on this PC (Chess on Lichess is always here).", 12.0));
    }
    for g in &a.games {
        let tagk = match g.level {
            Level::Well => Tag::Ok,
            Level::Roughly => Tag::Warn,
            Level::Wont => Tag::Bad,
        };
        let mode = if g.level == Level::Wont { "Menus and settings only".to_string() } else { format!("{} · Saved moves: {}", mode_words(g.mode), g.moves) };
        let next = next_mode(g.mode, matches!(a.brain, Have::Ready(_)));
        let teaching = a.teaching.as_ref().map(|t| t.game == g.id).unwrap_or(false);
        let mut r = Row::new().spacing(8.0).align_y(iced::Center).push(game_picture(g)).push(column![k::tx(p, g.name.clone(), 14.0), k::mu(p, mode, 11.0)].spacing(2.0).width(Length::Fill)).push(k::tag(p, g.level.words(), tagk));
        if g.level != Level::Wont {
            r = r.push(k::chip(p, "Change", Ch::Plain, Sz::Sm, Some(Msg::Mode(g.id.clone(), next))));
            r = r.push(k::chip(p, if teaching { "\u{25a0} Stop teaching" } else { "\u{1f3a5} Teach it a move" }, Ch::Plain, Sz::Sm, (a.teaching.is_none() || teaching).then(|| Msg::Teach(g.id.clone()))));
            r = r.push(k::chip(p, "Play", Ch::Acc, Sz::Sm, a.prefs.games.then(|| Msg::Play(g.name.clone()))));
        }
        r = r.push(k::chip(p, "Why?", Ch::Ghost, Sz::Sm, Some(Msg::Why(format!("{}: {}", g.name, g.why)))));
        c = c.push(k::card_fit(p, r));
    }
    c = c.push(k::line(p));
    c = c.push(row![k::mu(p, format!("Game brain: {}", a.brain.words()), 11.0), k::fill(), k::chip(p, "Settings", Ch::Ghost, Sz::Sm, Some(Msg::Go(Page::Settings)))].align_y(iced::Center));
    c = c.push(k::mu(p, "Coach: Claude Haiku, every 5 s", 11.0));
    c = c.push(k::mu(p, "Saved moves replay exactly, with no AI", 11.0));
    c.into()
}

/// The game's own picture (board "Games"): Steam's cover, cut to a 54 px square; a lettered tile when Steam has none.
fn game_picture<'a>(g: &game::Game) -> E<'a, Msg> {
    let sz = Length::Fixed(54.0);
    match &g.picture {
        Some(path) => container(iced::widget::image(iced::widget::image::Handle::from_path(path)).width(sz).height(sz).content_fit(iced::ContentFit::Cover))
            .width(sz)
            .height(sz)
            .clip(true)
            .into(),
        None => {
            let letters: String = g.name.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).collect();
            k::mark(&letters.to_uppercase(), k::rgb("#ffb36b"), k::rgb("#d9541e"), 54.0)
        }
    }
}

fn set_row<'a>(p: &hearth_ui::Pal, title: &str, sub: &str, right: E<'a, Msg>) -> E<'a, Msg> {
    k::card_fit(p, row![column![k::tx(p, title.to_string(), 14.0), k::mu(p, sub.to_string(), 11.0)].spacing(2.0).width(Length::Fill), right].spacing(12.0).align_y(iced::Center))
}

/// Turn by turn → Real time (once the game brain is downloaded) → Repeat a move → Turn by turn.
/// A game's mode on the Games page: real time says the coach watches too (board "Games").
pub fn mode_words(m: Mode) -> &'static str {
    if m == Mode::RealTime {
        "Real time + coach"
    } else {
        m.words()
    }
}

pub fn next_mode(m: Mode, brain_ready: bool) -> Mode {
    match m {
        Mode::TurnByTurn if brain_ready => Mode::RealTime,
        Mode::TurnByTurn | Mode::RealTime => Mode::Repeat,
        Mode::Repeat => Mode::TurnByTurn,
    }
}

/// A key drawn as a small white cap (the board's Super and Space).
fn keycap<'a>(key: &'static str) -> E<'a, Msg> {
    container(hearth_ui::ui::tb(key, 11.0, iced::Color::BLACK)).padding(k::pad(2.0, 7.0, 2.0, 7.0)).style(hearth_ui::ui::boxed(iced::Color::WHITE, 9.0, None)).into()
}

/// Settings › Game brain, in every state it can be in (board "Settings"): Get, the license and Agree, the download
/// with Cancel, Downloaded with Remove, or Get turned off with why.
fn brain_row(a: &App) -> E<'_, Msg> {
    let p = &a.p;
    let what = "NVIDIA's model, downloaded to this PC for your own use (about 2 GB, and about 3 GB more to run it on the graphics card). Not part of the Store app.";
    let mut c = Column::new().spacing(10.0);
    let right: E<'_, Msg> = match &a.brain {
        Have::Ready(_) => row![k::tag(p, "Downloaded \u{2713}", Tag::Ok), k::chip(p, "Remove", Ch::Ghost, Sz::Sm, Some(Msg::BrainRemove))].spacing(6.0).align_y(iced::Center).into(),
        Have::Getting(..) => k::chip(p, "Cancel", Ch::Plain, Sz::Sm, Some(Msg::BrainCancel)),
        Have::NoCard(_) => k::chip(p, "Get", Ch::Plain, Sz::Sm, None::<Msg>),
        Have::Broken(_) => k::chip(p, "Try again", Ch::Acc, Sz::Sm, (!a.brain_ask).then_some(Msg::BrainGet)),
        Have::NotDownloaded => k::chip(p, "Get", Ch::Acc, Sz::Sm, (!a.brain_ask).then_some(Msg::BrainGet)),
    };
    let sub = match &a.brain {
        Have::Ready(card) => format!("NVIDIA's model, downloaded to this PC for your own use. Runs on the {card}. Not part of the Store app."),
        Have::NotDownloaded => what.to_string(),
        other => format!("{what}\n{}", other.words()),
    };
    c = c.push(row![column![k::tx(p, "Game brain", 14.0), k::mu(p, sub, 11.0)].spacing(2.0).width(Length::Fill), right].spacing(12.0).align_y(iced::Center));
    if let Have::Getting(_, Some(f)) = a.brain {
        c = c.push(k::bar(p, f, 4.0, Length::Fill));
    }
    if a.brain_ask {
        c = c.push(k::line(p));
        c = c.push(k::para(p.text, "NitroGen is NVIDIA's, under the NVIDIA License: you may use it for non-commercial purposes only (playing and trying things on your own PC), and it may not be sold or used in a paid product. Hearth Pilot downloads it from NVIDIA's page on Hugging Face and its code from NVIDIA's GitHub, checks every file, and keeps it all in your own folder.", 12.0));
        c = c.push(row![k::chip(p, "Agree and download", Ch::Acc, Sz::Md, Some(Msg::BrainAgree)), k::chip(p, "Read the license", Ch::Plain, Sz::Md, Some(Msg::BrainLicense)), k::chip(p, "Not now", Ch::Ghost, Sz::Md, Some(Msg::BrainNo))].spacing(8.0));
    }
    k::card_fit(p, c)
}

fn settings(a: &App) -> E<'_, Msg> {
    let p = &a.p;
    let s = &a.prefs;
    let speed = |v: Speed, label: &str| (label.to_string(), s.speed == v, Msg::Set("speed", json!(v.key())));
    let two = |key: &'static str, cur: &str, opts: &[(&str, &str)]| k::seg(p, opts.iter().map(|(v, l)| (l.to_string(), cur == *v, Msg::Set(key, json!(v)))).collect());
    let mut c = Column::new().spacing(10.0).push(k::h1(p, "Settings"));
    c = c.push(set_row(p, "Speed", "Balanced is the default. Careful waits longer between steps.", k::seg(p, vec![speed(Speed::Careful, "Careful"), speed(Speed::Balanced, "Balanced"), speed(Speed::Fastest, "Fastest")])));
    // each one on or off by itself; both can be on
    let talk_sub = match (s.talk_key, s.wake_word) {
        (true, false) => "Super + Space: hold it while you talk, or tap it and talk.",
        (true, true) => "Super + Space, or say \u{201c}Pilot\u{201d}. The wake word keeps the microphone open; what's heard stays on this PC.",
        (false, true) => "Say \u{201c}Pilot\u{201d}, then what to do. Super + Space opens the launcher.",
        (false, false) => "Neither is on: press Talk in the app to talk. Super + Space opens the launcher.",
    };
    c = c.push(set_row(p, "Talk with", talk_sub, k::seg(p, vec![("Super + Space".into(), s.talk_key, Msg::Set("talkKey", json!(!s.talk_key))), ("Wake word".into(), s.wake_word, Msg::Set("wakeWord", json!(!s.wake_word)))])));
    c = c.push(set_row(p, "On a controller", "View + Guide, held, to talk.", k::switch(p, s.pad_chord, Some(Msg::Set("padChord", json!(!s.pad_chord))))));
    // hearing: the choice, and what it still needs
    let mut hear = Column::new().spacing(6.0).push(row![column![k::tx(p, "Hearing", 14.0), k::mu(p, "Heard on this PC: nothing you say leaves it.", 11.0)].spacing(2.0).width(Length::Fill), two("hearing", &s.hearing, &[("quick", "Quick"), ("accurate", "Most accurate")])].spacing(12.0).align_y(iced::Center));
    let engine_running = voice::engine_progress();
    if voice::engine().is_none() {
        let label = if engine_running.0 || a.getting.as_deref() == Some("engine") { format!("Building the speech engine\u{2026} {}", engine_running.1) } else { "The speech engine (whisper.cpp) is built on this PC once.".into() };
        hear = hear.push(row![k::mu(p, label, 11.0), k::fill(), k::chip(p, "Get it", Ch::Acc, Sz::Sm, (a.getting.is_none() && !engine_running.0).then_some(Msg::GetEngine))].align_y(iced::Center));
    }
    for (h, _, size, _) in voice::MODELS {
        let have = voice::have_model(h).is_some();
        let name = if h == "quick" { "Quick" } else { "Most accurate" };
        let right: E<'_, Msg> = if have {
            k::tag(p, "Downloaded \u{2713}", Tag::Ok)
        } else if a.getting.as_deref() == Some(h) {
            k::mu(p, format!("{} MB so far\u{2026}", voice::model_progress(h) / 1_000_000), 11.0)
        } else {
            k::chip(p, format!("Get ({size})"), Ch::Plain, Sz::Sm, a.getting.is_none().then(|| Msg::GetModel(h.to_string())))
        };
        hear = hear.push(row![k::mu(p, format!("{name} model"), 11.0), k::fill(), right].align_y(iced::Center));
    }
    c = c.push(k::card_fit(p, hear));
    c = c.push(set_row(p, "Say a short \u{201c}done\u{201d} out loud", "When a job is finished.", k::switch(p, s.say_done, Some(Msg::Set("sayDone", json!(!s.say_done))))));
    c = c.push(set_row(p, "Show what it reads on screen (green numbers)", "Say \u{201c}press 12\u{201d} to press one.", k::switch(p, s.show_numbers, Some(Msg::Set("showNumbers", json!(!s.show_numbers))))));
    c = c.push(set_row(p, "Quick steps", "Ithil runs on this PC (it can't look at pictures). ChatGPT uses your ChatGPT plan through Codex.", two("quickModel", &s.quick_model, &[("haiku", "Claude Haiku 5.5"), ("chatgpt", "ChatGPT"), ("ithil", "Ithil (this PC)")])));
    c = c.push(set_row(p, "Plans for bigger jobs", "Fast mode costs more per plan, and answers sooner.", two("planModel", &s.plan_model, &[("opus", "Claude Opus 5.5 (fast)"), ("chatgpt", "ChatGPT"), ("ithil", "Ithil (this PC)")])));
    // the Claude account
    let who = match a.signed_in {
        Some("key") => "Signed in with your Claude Console key (kept in your keyring)",
        Some(_) => "Signed in with your Claude Console account (ant auth login)",
        None => "Not signed in. Paste a key from the Claude Console, or run ant auth login.",
    };
    let mut acct = Column::new().spacing(8.0).push(row![column![k::tx(p, "Claude account", 14.0), k::mu(p, who, 11.0)].spacing(2.0).width(Length::Fill), k::chip(p, "Change", Ch::Plain, Sz::Md, Some(Msg::KeyOpen))].spacing(12.0).align_y(iced::Center));
    if let Some(key) = &a.key {
        acct = acct.push(
            row![
                text_input("sk-ant-\u{2026}", key).secure(true).on_input(Msg::KeyText).on_submit(Msg::KeySave).padding(8.0).width(Length::Fill),
                k::chip(p, "Keep it", Ch::Acc, Sz::Md, (!key.trim().is_empty()).then_some(Msg::KeySave)),
                k::chip(p, "Remove key", Ch::Bad, Sz::Md, (a.signed_in == Some("key")).then_some(Msg::KeyRemove)),
            ]
            .spacing(8.0)
            .align_y(iced::Center),
        );
    }
    c = c.push(k::card_fit(p, acct));
    c = c.push(set_row(p, "Play games", "Single-player only, whatever this says.", k::switch(p, s.games, Some(Msg::Set("games", json!(!s.games))))));
    c = c.push(brain_row(a));
    let mut always = Column::new().spacing(4.0).push(row![k::tx(p, "Always ask before", 14.0), k::fill(), k::tag(p, "Always on", Tag::Dk)]);
    for w in crate::act::ALWAYS {
        always = always.push(k::mu(p, format!("\u{2022}  {w}"), 12.0));
    }
    c = c.push(k::card_fit(p, always));
    c.into()
}

fn view(a: &App) -> Element<'_, Msg> {
    let p = &a.p;
    let nav = |pg: Page, label: &str| k::side_row(p, k::tx(p, label.to_string(), 13.0), a.page == pg, 22.0, Msg::Go(pg));
    let side = k::side(p, column![nav(Page::Home, "Home"), nav(Page::Games, "Games"), nav(Page::Settings, "Settings")].spacing(4.0), 170.0);
    let page = match a.page {
        Page::Home => home(a),
        Page::Games => games(a),
        Page::Settings => settings(a),
    };
    let mut body = Column::new().push(scrollable(container(page).padding(k::pad(18.0, 24.0, 18.0, 24.0))).height(Length::Fill));
    if !a.said.is_empty() {
        body = body.push(container(k::said(p, &a.said)).padding(k::pad(0.0, 24.0, 10.0, 24.0)));
    }
    let main: E<'_, Msg> = row![side, body.width(Length::Fill)].into();
    let bar = k::Bar {
        letters: "P",
        from: k::rgb("#ffa861"),
        to: k::rgb("#d9541e"),
        title: "Hearth Pilot",
        line: "· tell your PC what to do".into(),
        middle: None,
        right: vec![],
        msgs: TitleMsgs { drag: Msg::Drag, maximize: Msg::Max, minimize: Some(Msg::Min), close: Msg::WClose },
        open: Msg::Describe(hearth_ui::describe::DMsg::Open),
    };
    k::window(p, &a.describe, bar, main, ("Hearth Pilot", "Claude by Anthropic · whisper.cpp (MIT)"), Msg::Resize, Msg::Describe)
}

fn stamp() -> Vec<Option<(std::time::SystemTime, u64)>> {
    [history::file(), k::settings_path(prefs::APP), pad::moves_file()].iter().map(|f| std::fs::metadata(f).ok().and_then(|m| Some((m.modified().ok()?, m.len())))).collect()
}

/// () when the history, the settings or the saved moves change (a job just finished): one thread, every 2 s.
fn watch() -> futures::channel::mpsc::UnboundedReceiver<()> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = std::thread::Builder::new().name("hearth-pilot-watch".into()).stack_size(64 * 1024).spawn(move || {
        let mut last = stamp();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let now = stamp();
            if now != last {
                last = now;
                if tx.unbounded_send(()).is_err() {
                    return;
                }
            }
        }
    });
    rx
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut s = vec![Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme), Subscription::run(watch).map(|_| Msg::Refresh)];
    if a.getting.is_some() || matches!(a.brain, Have::Getting(..)) {
        s.push(iced::time::every(std::time::Duration::from_secs(1)).map(|_| Msg::Tick));
    }
    Subscription::batch(s)
}

pub fn run() -> iced::Result {
    let w = app::window("hearth-pilot", (1100.0, 760.0), (640.0, 480.0));
    iced::application(App::new, update, view).title(|_: &App| "Hearth Pilot".to_string()).subscription(subscription).theme(|a: &App| app::iced_theme(&a.p)).window(w).default_font(app::INTER).run()
}
