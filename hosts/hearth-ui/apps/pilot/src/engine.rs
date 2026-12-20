//! The engine: runs in the voice bar's process and ties hearing, reading the screen, the brain and the actions
//! together. It holds one snapshot of what's happening (`View`) and hands a copy to the bar each time it changes, so
//! the bar draws nothing and uses no CPU while nothing happens.

use crate::act::{self, Risk};
use crate::brain::{self, Step, Who};
use crate::files;
use crate::game;
use crate::history::{self, Job};
use crate::link::Cmd;
use crate::prefs::{self, Prefs};
use crate::reflex::{self, Reflex};
use crate::see::{self, Screen};
use crate::voice;
use futures::channel::mpsc::UnboundedSender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Hidden,
    Listening,
    Thinking,
    Acting,
    Asking,
    Playing,
    Done,
    Problem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ok,
    Now,
    Wait,
    Bad,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub mark: Mark,
    pub text: String,
    pub sub: String,
}

/// A green (read from the app) or amber (found in a picture) numbered box.
#[derive(Debug, Clone, PartialEq)]
pub struct Num {
    pub n: usize,
    pub place: (i32, i32, i32, i32),
    pub from_picture: bool,
    pub name: String,
    /// "button", "text box", "tab": what the AI is told it is (the "What Hearth Pilot gets" panel)
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub phase: Phase,
    /// what it heard so far (live while you talk)
    pub heard: String,
    /// how loud you are, 0 to 1 (the wave)
    pub level: f32,
    /// "Balanced speed · Claude Haiku for quick steps"
    pub brain: String,
    pub steps: Vec<Line>,
    pub actions: u32,
    pub plans: u32,
    pub pictures: u32,
    pub secs: f64,
    /// heard on this PC (nothing you said left it)
    pub heard_here: bool,
    pub ask: Option<Risk>,
    /// the last line it says ("Done", or why it stopped)
    pub said: String,
    /// a button that fixes the problem: (label, what it runs)
    pub fix: Option<(String, String)>,
    pub numbers: Vec<Num>,
    /// it has the mouse and keyboard right now (the orange frame)
    pub in_control: bool,
    pub game: Option<game::Live>,
    /// the app in front, for the numbers panel
    pub app: String,
}

pub fn brain_label(p: &Prefs) -> String {
    let speed = match p.speed {
        prefs::Speed::Careful => "Careful",
        prefs::Speed::Balanced => "Balanced speed",
        prefs::Speed::Fastest => "Fastest",
    };
    let quick = match p.quick_model.as_str() {
        "ithil" => "Ithil on this PC",
        "chatgpt" => "ChatGPT",
        _ => "Claude Haiku",
    };
    format!("{speed} · {quick} for quick steps")
}

/// What the person said to a pending ask.
#[derive(Debug, Clone, PartialEq)]
enum Reply {
    Yes,
    No,
    Words(String),
}

pub struct Engine {
    view: Mutex<View>,
    watchers: Mutex<Vec<UnboundedSender<View>>>,
    stop: Arc<AtomicBool>,
    busy: AtomicBool,
    reply: Mutex<Option<Reply>>,
    replied: Condvar,
    rec: Mutex<Option<voice::Rec>>,
    /// the talk key went down while an ask card was up: what's heard answers it
    answering: AtomicBool,
    started: Mutex<Option<Instant>>,
    /// (what was asked, what it did) for "again" and "undo"
    last: Mutex<(String, String)>,
    numbers_on: AtomicBool,
    /// the screen, read while you were still talking (used if it's under 3 seconds old)
    warm: Mutex<Option<(Instant, see::Screen)>>,
    /// a safe step already done on your first words, before you let go: (the request it was, tidied; what it did)
    early: Mutex<Option<(String, String)>>,
    /// the talk key is held down (the bar sees it let go); while it's held, quiet doesn't end listening
    pub held: AtomicBool,
    /// no overlay can be drawn (Steam Game Mode): what's happening is written to now_file() for Hearth Pilot's panel
    headless: AtomicBool,
    published: Mutex<String>,
}

/// What's happening, for the Game Mode panel when there's no bar: $XDG_RUNTIME_DIR/hearth-pilot-now.json.
pub fn now_file() -> std::path::PathBuf {
    crate::link::path().with_file_name("hearth-pilot-now.json")
}

fn phase_word(p: Phase) -> &'static str {
    match p {
        Phase::Hidden => "idle",
        Phase::Listening => "listening",
        Phase::Thinking => "thinking",
        Phase::Acting => "working",
        Phase::Asking => "asking",
        Phase::Playing => "playing",
        Phase::Done => "done",
        Phase::Problem => "problem",
    }
}

/// The panel's copy of the view (only what it shows; the wave's level isn't in it, so it's written only when
/// something it shows changes).
pub fn now_json(v: &View) -> serde_json::Value {
    serde_json::json!({
        "phase": phase_word(v.phase),
        "heard": v.heard,
        "said": v.said,
        "step": v.steps.last().map(|l| l.text.clone()).unwrap_or_default(),
        "ask": v.ask.as_ref().map(|r| serde_json::json!({"question": r.question, "detail": r.detail, "yes": r.yes, "no": r.no})),
        "playing": v.game.is_some(),
    })
}

/// Below this, nobody's talking (voice::level, 0 to 1).
const QUIET: f32 = 0.06;

static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

pub fn get() -> Arc<Engine> {
    ENGINE
        .get_or_init(|| {
            Arc::new(Engine {
                view: Mutex::new(View { brain: brain_label(&prefs::load()), ..Default::default() }),
                watchers: Mutex::new(Vec::new()),
                stop: Arc::new(AtomicBool::new(false)),
                busy: AtomicBool::new(false),
                reply: Mutex::new(None),
                replied: Condvar::new(),
                rec: Mutex::new(None),
                answering: AtomicBool::new(false),
                started: Mutex::new(None),
                last: Mutex::new((String::new(), String::new())),
                numbers_on: AtomicBool::new(false),
                warm: Mutex::new(None),
                early: Mutex::new(None),
                held: AtomicBool::new(false),
                headless: AtomicBool::new(false),
                published: Mutex::new(String::new()),
            })
        })
        .clone()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Yes-or-no words heard while an ask card is up.
pub fn yes_or_no(heard: &str) -> Option<bool> {
    let l = heard.to_lowercase();
    let words: Vec<&str> = l.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    let no = ["no", "don't", "dont", "nope", "cancel", "stop", "wait", "nah"];
    let yes = ["yes", "yeah", "yep", "sure", "send", "ok", "okay", "go", "do", "delete", "buy", "install"];
    if words.iter().any(|w| no.contains(w)) {
        return Some(false);
    }
    if words.iter().any(|w| yes.contains(w)) {
        return Some(true);
    }
    None
}

impl Engine {
    /// The bar asks for copies of the view from here on.
    pub fn watch(&self, tx: UnboundedSender<View>) {
        let _ = tx.unbounded_send(lock(&self.view).clone());
        lock(&self.watchers).push(tx);
    }

    fn change(&self, f: impl FnOnce(&mut View)) {
        let v = {
            let mut v = lock(&self.view);
            f(&mut v);
            if let Some(s) = *lock(&self.started) {
                v.secs = s.elapsed().as_secs_f64();
            }
            v.clone()
        };
        lock(&self.watchers).retain(|tx| tx.unbounded_send(v.clone()).is_ok());
        if self.headless.load(Ordering::SeqCst) {
            self.publish(&v);
        }
    }

    /// No overlay here (Steam Game Mode): from now on what's happening is written for the panel.
    pub fn go_headless(&self) {
        self.headless.store(true, Ordering::SeqCst);
        let v = self.view();
        self.publish(&v);
    }

    fn publish(&self, v: &View) {
        let s = now_json(v).to_string();
        let mut last = lock(&self.published);
        if *last == s {
            return;
        }
        let f = now_file();
        let tmp = f.with_extension("json.tmp");
        if std::fs::write(&tmp, &s).and_then(|_| std::fs::rename(&tmp, &f)).is_ok() {
            *last = s;
        }
    }

    pub fn view(&self) -> View {
        lock(&self.view).clone()
    }

    /// For CI's pictures only (`hearth-pilot bar --show talk|see|ask|game`): the bar as each approved board shows it,
    /// with nothing heard, read or pressed. Never reached from the person's own use.
    pub fn show(&self, what: &str) {
        let line = |mark, text: &str, sub: &str| Line { mark, text: text.into(), sub: sub.into() };
        let p = prefs::load();
        self.change(|v| {
            *v = View { brain: brain_label(&p), heard_here: true, ..View::default() };
            match what {
                "listen" => {
                    v.phase = Phase::Listening;
                    v.heard = "install Discord and send Sam the link to tonight's".into();
                    v.level = 0.6;
                }
                "see" => {
                    v.phase = Phase::Acting;
                    v.in_control = true;
                    v.app = "Files".into();
                    v.numbers = (1..=17).map(|n| Num { n, place: (40 + (n as i32 % 4) * 220, 120 + (n as i32 / 4) * 90, 180, 36), from_picture: n == 17, name: format!("Item {n}"), role: if n == 17 { "text in picture".into() } else { "button".into() } }).collect();
                }
                "ask" => {
                    v.phase = Phase::Asking;
                    v.in_control = true;
                    v.ask = Some(Risk { question: "Send this to Sam on Discord?".into(), detail: "On at 8 tonight? Here's the link to the lobby.".into(), yes: "Send".into(), no: "Don't send".into(), words: true });
                }
                "game" => {
                    v.phase = Phase::Playing;
                    v.in_control = true;
                    let mut pad = crate::pad::State::default();
                    pad.set(crate::pad::BTN_A, true);
                    pad.lx = 0.7;
                    v.game = Some(game::Live { game: "Balatro".into(), goal: "Win the first blind".into(), mode: "Turn by turn".into(), level: "Plays well".into(), started: hearth_ui::time::now() - 120, say: "Playing the pair of kings.".into(), pad, turns: 9, cost: 0.02, brain: "Downloaded; this game plays turn by turn".into() });
                }
                _ => {
                    v.phase = Phase::Acting;
                    v.in_control = true;
                    v.heard = "Clean up my Downloads: put the pictures in Pictures and delete the installers".into();
                    v.steps = vec![
                        line(Mark::Ok, "Opened Downloads", "0.3 s · read from Files, no picture"),
                        line(Mark::Ok, "Found 12 pictures and 4 installers", "0.4 s · read from Files"),
                        line(Mark::Now, "Moving the pictures to Pictures", "1.1 s"),
                        line(Mark::Wait, "Delete the 4 installers (asks you first)", ""),
                    ];
                    v.actions = 9;
                    v.plans = 1;
                    v.secs = 3.8;
                }
            }
        });
    }

    fn step_now(&self, text: &str, sub: &str) {
        self.change(|v| {
            for l in v.steps.iter_mut().filter(|l| l.mark == Mark::Now) {
                l.mark = Mark::Ok;
            }
            v.steps.push(Line { mark: Mark::Now, text: text.into(), sub: sub.into() });
        });
    }

    fn step_done(&self, sub: &str) {
        let at = lock(&self.started).map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0);
        self.change(|v| {
            if let Some(l) = v.steps.iter_mut().rev().find(|l| l.mark == Mark::Now) {
                l.mark = Mark::Ok;
                l.sub = if sub.is_empty() { format!("{at:.1} s") } else { format!("{at:.1} s · {sub}") };
            }
        });
    }

    fn step_bad(&self, why: &str) {
        self.change(|v| {
            if let Some(l) = v.steps.iter_mut().rev().find(|l| l.mark == Mark::Now) {
                l.mark = Mark::Bad;
                l.sub = why.into();
            }
        });
    }

    pub fn handle(self: &Arc<Self>, cmd: Cmd) {
        match cmd {
            Cmd::Talk => self.talk(),
            Cmd::TalkEnd => self.talk_end(),
            Cmd::Stop => self.stop_all(),
            Cmd::Do(t) => self.spawn_run(t, false),
            Cmd::Answer(b) => self.give(if b { Reply::Yes } else { Reply::No }),
            Cmd::Words(w) => self.give(Reply::Words(w)),
            Cmd::Numbers(on) => self.numbers(on),
            // the wake word's listener reads the setting itself; this only made sure the bar is running
            Cmd::Wake => {}
            Cmd::Play(name) => {
                let goal = "Play for me".to_string();
                let me = self.clone();
                if !self.busy.swap(true, Ordering::SeqCst) {
                    std::thread::spawn(move || me.play(&name, &goal));
                }
            }
        }
    }

    /// Nothing is being heard, done or asked: the wake word may listen.
    pub fn idle(&self) -> bool {
        !self.busy.load(Ordering::SeqCst) && lock(&self.rec).is_none() && matches!(self.view().phase, Phase::Hidden | Phase::Done | Phase::Problem)
    }

    /// The wake word was heard: with words after it ("Pilot, open Steam") they're done; alone, it listens as a tap of
    /// the talk key does, until you've finished talking.
    pub fn woke(self: &Arc<Self>, rest: String) {
        if rest.trim().is_empty() {
            self.talk();
            self.held.store(false, Ordering::SeqCst);
        } else {
            self.spawn_run(rest, true);
        }
    }

    fn give(&self, r: Reply) {
        *lock(&self.reply) = Some(r);
        self.replied.notify_all();
    }

    /// The talk key went down.
    fn talk(self: &Arc<Self>) {
        let phase = self.view().phase;
        if matches!(phase, Phase::Acting | Phase::Thinking | Phase::Playing) {
            // talking while it works stops it
            self.stop_all();
            return;
        }
        self.answering.store(phase == Phase::Asking, Ordering::SeqCst);
        let p = prefs::load();
        if let Some(why) = voice::missing(&p.hearing) {
            self.change(|v| {
                v.phase = Phase::Problem;
                v.said = why;
                v.fix = Some(("Set up hearing".into(), "settings".into()));
            });
            return;
        }
        let rec = match voice::start() {
            Ok(r) => r,
            Err(e) => {
                self.change(|v| {
                    v.phase = Phase::Problem;
                    v.said = e;
                    v.fix = Some(("Try again".into(), "talk".into()));
                });
                return;
            }
        };
        let file = rec.file.clone();
        *lock(&self.rec) = Some(rec);
        self.held.store(true, Ordering::SeqCst);
        if phase != Phase::Asking {
            *lock(&self.early) = None;
            *lock(&self.started) = None;
            self.change(|v| {
                *v = View { phase: Phase::Listening, brain: brain_label(&p), heard_here: true, numbers: v.numbers.clone(), app: v.app.clone(), ..Default::default() };
            });
        }
        // it starts on the first words: the screen is read and the sign-in made ready while you talk, so the first
        // step doesn't wait for either
        if phase != Phase::Asking {
            let me = self.clone();
            std::thread::spawn(move || {
                let s = see::read();
                *lock(&me.warm) = Some((Instant::now(), s));
            });
            if p.quick_model == "haiku" || p.plan_model == "opus" {
                std::thread::spawn(brain::warm);
            }
        }
        // the wave and the live words, while the key is held
        let me = self.clone();
        let hearing = p.hearing.clone();
        std::thread::spawn(move || {
            let mut last_partial = Instant::now();
            let mut busy_hearing = false;
            // the last live words, to know they've settled before a step starts on them
            let mut before = String::new();
            let began = Instant::now();
            let mut spoke = false;
            let mut quiet = Instant::now();
            while lock(&me.rec).is_some() {
                std::thread::sleep(Duration::from_millis(100));
                let Ok(bytes) = std::fs::read(&file) else { continue };
                let pcm = voice::samples(&bytes);
                let tail = &pcm[pcm.len().saturating_sub(3200)..];
                let level = voice::level(tail);
                me.change(|v| v.level = level);
                // it stops by itself once you've finished talking (a tap of the key, or the key's release never seen)
                if level > QUIET {
                    spoke = true;
                    quiet = Instant::now();
                } else if {
                    // held: you may pause to think, so it waits longer (and if the key's release is never seen, it
                    // still ends)
                    let held = me.held.load(Ordering::SeqCst);
                    let pause = Duration::from_millis(if held { 2600 } else { 1600 });
                    (spoke && quiet.elapsed() > pause) || (!spoke && began.elapsed() > Duration::from_secs(if held { 12 } else { 8 }))
                } {
                    if spoke {
                        me.talk_end();
                    } else {
                        me.cancel_listening("I didn't hear anything.");
                    }
                    return;
                }
                if began.elapsed() > Duration::from_secs(60) {
                    me.talk_end();
                    return;
                }
                if !busy_hearing && last_partial.elapsed() > Duration::from_millis(1100) && pcm.len() > 8000 {
                    busy_hearing = true;
                    let snap = std::env::temp_dir().join(format!("hearth-pilot-part-{}.wav", std::process::id()));
                    if std::fs::write(&snap, voice::wav(pcm)).is_ok() {
                        if let Ok(t) = voice::hear(&snap, &hearing, true) {
                            if lock(&me.rec).is_some() && !t.is_empty() {
                                me.change(|v| v.heard = t.clone());
                                // it starts on the first words: a safe step, once the words for it have settled (heard
                                // the same twice, or you paused after them)
                                let now = reflex::tidy(&t);
                                let settled = now == before || (spoke && quiet.elapsed() > Duration::from_millis(350));
                                before = now;
                                if settled {
                                    me.early_step(&t);
                                }
                            }
                        }
                        let _ = std::fs::remove_file(&snap);
                    }
                    last_partial = Instant::now();
                    busy_hearing = false;
                }
            }
        });
    }

    /// While you're still talking: does a safe step (reflex::early_ok) the moment the words for it have settled, once
    /// per talk, never while an ask card is up or a job runs. What you say after it decides the rest (run()).
    fn early_step(self: &Arc<Self>, heard: &str) {
        if self.answering.load(Ordering::SeqCst) || self.busy.load(Ordering::SeqCst) {
            return;
        }
        let Some(r) = reflex::parse(heard).filter(Reflex::early_ok) else { return };
        // held while the step is done, so the job that starts when you let go waits for it
        let mut early = lock(&self.early);
        if early.is_some() {
            return;
        }
        let done = match &r {
            Reflex::Open(a) => act::open(a),
            Reflex::SwitchTo(a) => act::switch_to(a),
            Reflex::Scroll(d, n) => act::scroll(*d == "down", *n),
            Reflex::Volume(w) => act::volume(w),
            Reflex::Window(w) => act::window(w, ""),
            Reflex::ShowNumbers(on) => {
                self.numbers(*on);
                Ok(())
            }
            _ => return,
        };
        if done.is_ok() {
            // the screen read while you talked is no longer how it is
            *lock(&self.warm) = None;
            *early = Some((reflex::tidy(heard), r.words()));
        }
    }

    /// The talk key came up: hear it all, then do it.
    fn talk_end(self: &Arc<Self>) {
        let Some(rec) = lock(&self.rec).take() else { return };
        self.held.store(false, Ordering::SeqCst);
        let answering = self.answering.swap(false, Ordering::SeqCst);
        if !answering {
            self.change(|v| {
                v.phase = Phase::Thinking;
                v.level = 0.0;
            });
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let file = voice::stop(rec);
            let heard = voice::hear(&file, &prefs::load().hearing, false);
            let _ = std::fs::remove_file(&file);
            match heard {
                Ok(t) if answering => {
                    *lock(&me.early) = None;
                    me.change(|v| v.heard = t.clone());
                    match yes_or_no(&t) {
                        Some(b) => me.give(if b { Reply::Yes } else { Reply::No }),
                        None => me.change(|v| v.said = "Say \u{201c}yes\u{201d} or \u{201c}no\u{201d}, or press a button.".into()),
                    }
                }
                Ok(t) if t.trim().is_empty() => {
                    *lock(&me.early) = None;
                    me.change(|v| {
                        v.phase = Phase::Problem;
                        v.said = "I didn't catch that. Hold Super+Space while you talk.".into();
                        v.fix = Some(("Try again".into(), "talk".into()));
                    })
                }
                Ok(t) => {
                    me.change(|v| v.heard = t.clone());
                    me.spawn_run(t, true);
                }
                Err(e) => {
                    *lock(&me.early) = None;
                    me.change(|v| {
                        v.phase = Phase::Problem;
                        v.said = e;
                        v.fix = Some(("Set up hearing".into(), "settings".into()));
                    })
                }
            }
        });
    }

    fn cancel_listening(&self, why: &str) {
        if let Some(r) = lock(&self.rec).take() {
            let f = voice::stop(r);
            let _ = std::fs::remove_file(f);
        }
        self.held.store(false, Ordering::SeqCst);
        self.change(|v| {
            v.phase = Phase::Problem;
            v.said = format!("{why} Press Super+Space and talk.");
            v.fix = Some(("Try again".into(), "talk".into()));
        });
    }

    /// The bar saw the talk key let go.
    pub fn key_up(self: &Arc<Self>, held_ms: u128) {
        self.held.store(false, Ordering::SeqCst);
        // a quick tap keeps listening until you've finished talking
        if held_ms > 350 {
            self.talk_end();
        }
    }

    pub fn stop_all(&self) {
        self.stop.store(true, Ordering::SeqCst);
        *lock(&self.early) = None;
        self.give(Reply::No);
        if let Some(r) = lock(&self.rec).take() {
            let f = voice::stop(r);
            let _ = std::fs::remove_file(f);
            if !self.busy.load(Ordering::SeqCst) {
                self.change(|v| v.phase = Phase::Hidden);
            }
        }
        if !self.busy.load(Ordering::SeqCst) && matches!(self.view().phase, Phase::Done | Phase::Problem) {
            self.change(|v| v.phase = Phase::Hidden);
        }
    }

    /// Shows or hides the numbers over what can be pressed.
    pub fn numbers(&self, on: bool) {
        self.numbers_on.store(on, Ordering::SeqCst);
        if !on {
            self.change(|v| v.numbers.clear());
            return;
        }
        let s = see::read();
        self.change(|v| {
            v.app = s.app.clone();
            v.numbers = nums(&s);
        });
    }

    fn spawn_run(self: &Arc<Self>, text: String, heard_here: bool) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || me.run(&text, heard_here));
    }

    /// Does what was said, start to end.
    fn run(self: &Arc<Self>, text: &str, heard_here: bool) {
        self.stop.store(false, Ordering::SeqCst);
        // Esc twice or your own mouse stops it (Firebox, hands.rs)
        crate::hands::start(self.stop.clone());
        *lock(&self.started) = Some(Instant::now());
        let p = prefs::load();
        self.change(|v| {
            *v = View { phase: Phase::Thinking, heard: text.into(), brain: brain_label(&p), heard_here, numbers: v.numbers.clone(), app: v.app.clone(), ..Default::default() };
        });
        let asked = text;
        // a safe step already done while you talked: shown as done, and what you said after it is what's left
        let early = if heard_here { lock(&self.early).take() } else { None };
        let rest;
        let text: &str = match &early {
            Some((done, words)) => {
                self.change(|v| v.steps.push(Line { mark: Mark::Ok, text: words.clone(), sub: "while you talked · no AI".into() }));
                match reflex::after_early(done, asked) {
                    None => {
                        let job = Job { at: hearth_ui::time::now(), asked: asked.into(), no_ai: true, actions: 1, ..Default::default() };
                        *lock(&self.warm) = None;
                        self.finish(job, Ok(words.clone()), &p);
                        return;
                    }
                    Some(r) => {
                        rest = r;
                        &rest
                    }
                }
            }
            None => asked,
        };
        let lower = text.trim().to_lowercase();
        if lower.starts_with("play ") && p.games {
            let (name, goal) = match lower.split_once(" and ") {
                Some((n, _)) => (n.to_string(), text.to_string()),
                None => (lower.clone(), "Play for me".to_string()),
            };
            *lock(&self.warm) = None;
            self.play(&name, &goal);
            return;
        }
        let mut job = Job { at: hearth_ui::time::now(), asked: asked.into(), actions: early.is_some() as u32, ..Default::default() };
        let result = match reflex::parse(text) {
            Some(r) => {
                job.no_ai = true;
                self.reflex(r, &p, &mut job)
            }
            None => self.ai_job(text, &p, &mut job),
        };
        *lock(&self.warm) = None;
        self.finish(job, result, &p);
    }

    fn reflex(self: &Arc<Self>, r: Reflex, p: &Prefs, job: &mut Job) -> Result<String, String> {
        let words = r.words();
        self.step_now(&words, "");
        self.change(|v| {
            v.phase = Phase::Acting;
            v.in_control = true;
        });
        let done = match &r {
            Reflex::Open(a) => act::open(a),
            Reflex::Window(w) => act::window(w, ""),
            Reflex::SwitchTo(a) => act::switch_to(a),
            Reflex::Scroll(d, n) => act::scroll(*d == "down", *n),
            Reflex::Type(t) => {
                let s = self.screen_now();
                match act::step_risk(&Step::Type { into: None, text: t.clone() }, &s) {
                    Some(risk) if !self.ask(risk.clone(), job)? => return Ok("Didn't type it.".into()),
                    _ => act::type_text(t),
                }
            }
            Reflex::Keys(k) => {
                let s = self.screen_now();
                match act::step_risk(&Step::Keys(k.clone()), &s) {
                    Some(risk) if !self.ask(risk.clone(), job)? => return Ok("Didn't send. Nothing went.".into()),
                    _ => act::keys(k),
                }
            }
            Reflex::PressNumber(n) => self.press_checked(*n, job),
            Reflex::PressNamed(name) => {
                let s = self.screen_now();
                let found = see::named(&s, name);
                match found.as_slice() {
                    [one] => {
                        let id = one.id;
                        self.press_checked(id, job)
                    }
                    _ => {
                        // not exactly one: the planner works it out
                        job.no_ai = false;
                        self.change(|v| v.steps.clear());
                        return self.ai_job(&format!("press {name}"), p, job);
                    }
                }
            }
            Reflex::Volume(w) => act::volume(w),
            Reflex::Stop => Ok(()),
            Reflex::Undo => {
                // a job that moved files: put them back exactly, with no AI
                if let Some(j) = history::load().ok().and_then(|js| js.into_iter().find(|j| j.game.is_empty())) {
                    if !j.moved.moves.is_empty() && !j.undone {
                        return history::undo_files(j.at);
                    }
                }
                let (_, did) = lock(&self.last).clone();
                if did.is_empty() {
                    return Err("There's nothing to take back yet.".into());
                }
                job.no_ai = false;
                return self.ai_job(&format!("Undo the last job, which was: {did}"), p, job);
            }
            Reflex::Again => {
                let (asked, _) = lock(&self.last).clone();
                if asked.is_empty() {
                    return Err("There's nothing to do again yet.".into());
                }
                job.asked = asked.clone();
                job.no_ai = reflex::parse(&asked).is_some();
                self.change(|v| v.steps.clear());
                return match reflex::parse(&asked) {
                    Some(Reflex::Again) | None => {
                        job.no_ai = false;
                        self.ai_job(&asked, p, job)
                    }
                    Some(r2) => self.reflex(r2, p, job),
                };
            }
            Reflex::ShowNumbers(on) => {
                self.numbers(*on);
                Ok(())
            }
        };
        match done {
            Ok(()) => {
                job.actions += 1;
                self.step_done("no AI");
                Ok(words)
            }
            Err(e) => {
                self.step_bad(&e);
                Err(e)
            }
        }
    }

    /// The screen as it is now: the copy read while you talked when it's under 3 seconds old and nothing has been done
    /// since (each job ends by dropping it), else read now.
    fn screen_now(&self) -> Screen {
        if let Some((at, s)) = lock(&self.warm).as_ref() {
            if at.elapsed() < Duration::from_secs(3) {
                return s.clone();
            }
        }
        see::read()
    }

    /// Presses a numbered control, asking first when it's risky.
    fn press_checked(&self, n: usize, job: &mut Job) -> Result<(), String> {
        let s = self.screen_now();
        if let Some(risk) = act::step_risk(&Step::Press(n), &s) {
            if !self.ask(risk, job)? {
                return Err("Didn't press it. Nothing changed.".into());
            }
        }
        act::press(&s, n)
    }

    /// Puts up the ask card and waits for the answer (a minute with no answer is a no). Ok(true) is a yes.
    fn ask(&self, mut risk: Risk, job: &mut Job) -> Result<bool, String> {
        loop {
            *lock(&self.reply) = None;
            self.change(|v| {
                v.phase = Phase::Asking;
                v.ask = Some(risk.clone());
                v.in_control = false;
            });
            let deadline = Instant::now() + Duration::from_secs(60);
            let mut got = lock(&self.reply);
            while got.is_none() && Instant::now() < deadline && !self.stop.load(Ordering::SeqCst) {
                got = self.replied.wait_timeout(got, Duration::from_millis(250)).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0);
            }
            let r = got.take();
            drop(got);
            self.change(|v| {
                v.ask = None;
                v.phase = Phase::Acting;
                v.in_control = true;
            });
            match r {
                Some(Reply::Yes) => {
                    job.said_yes = true;
                    return Ok(true);
                }
                Some(Reply::Words(w)) if risk.words => {
                    // swap the words in the box, then ask again with the new ones
                    act::keys("ctrl+a")?;
                    act::type_text(&w)?;
                    risk.detail = w;
                }
                _ => return Ok(false),
            }
        }
    }

    fn ai_job(self: &Arc<Self>, text: &str, p: &Prefs, job: &mut Job) -> Result<String, String> {
        let mut who = if brain::needs_plan(text) { Who::Plan } else { Who::Quick };
        let mut done_lines: Vec<String> = Vec::new();
        let mut want_look = false;
        let mut said = String::new();
        // folders it was shown (the last two), for the next turns
        let mut listed: Vec<String> = Vec::new();
        let home = hearth_ui::paths::home();
        for _ in 0..p.speed.turns() {
            if self.stop.load(Ordering::SeqCst) {
                return Ok("Stopped.".into());
            }
            self.change(|v| {
                v.phase = Phase::Thinking;
                v.in_control = false;
            });
            // the screen read while you talked, if it's fresh and nothing has been done since; else read it now
            let s = if done_lines.is_empty() { self.screen_now() } else { see::read() };
            // from here on things change on screen, so the copy read while you talked is no longer good
            *lock(&self.warm) = None;
            let (wins, front) = act::windows();
            let mut context = String::new();
            if !done_lines.is_empty() {
                context.push_str(&format!("Done so far:\n{}\n\n", done_lines.join("\n")));
            }
            for l in &listed {
                context.push_str(&format!("{l}\n\n"));
            }
            let titles: Vec<String> = wins.iter().map(|(t, a)| if a.is_empty() { t.clone() } else { format!("{t} ({a})") }).collect();
            context.push_str(&format!("Windows open: {} (front: {front})\n\n", titles.join("; ")));
            if s.found {
                context.push_str(&format!("Controls in {} \u{2014} {}:\n{}", s.app, s.window, see::lines(&s)));
            } else {
                context.push_str(&format!("The app in front doesn't list its controls ({}).", s.why));
                want_look = true;
            }
            if self.numbers_on.load(Ordering::SeqCst) {
                let n = nums(&s);
                let app = s.app.clone();
                self.change(|v| {
                    v.numbers = n;
                    v.app = app;
                });
            }
            let picture = if want_look {
                match act::look() {
                    Ok((d, k, _, _)) => {
                        job.pictures += 1;
                        self.change(|v| v.pictures += 1);
                        Some((d, k))
                    }
                    Err(_) => None,
                }
            } else {
                None
            };
            want_look = false;
            let pic = picture.as_ref().map(|(d, k)| (d.as_str(), *k));
            let asked_at = Instant::now();
            let t = match brain::turn(who, p, text, &context, pic) {
                Ok(t) => t,
                Err(e) if who == Who::Quick && !e.contains("isn't signed in") && !e.contains("didn't accept") => {
                    who = Who::Plan;
                    brain::turn(who, p, text, &context, pic)?
                }
                Err(e) => return Err(e),
            };
            if who == Who::Plan {
                job.plans += 1;
                self.change(|v| v.plans += 1);
            }
            job.cost += t.cost;
            if !t.say.is_empty() {
                said = t.say.clone();
            }
            let think = asked_at.elapsed().as_secs_f64();
            let mut failed = false;
            for step in &t.steps {
                if self.stop.load(Ordering::SeqCst) {
                    return Ok("Stopped.".into());
                }
                let words = step_words(step, &s);
                let how = if s.found { format!("read from {}, no picture", if s.app.is_empty() { "the app" } else { &s.app }) } else { "from a picture".to_string() };
                self.step_now(&words, "");
                self.change(|v| {
                    v.phase = Phase::Acting;
                    v.in_control = true;
                });
                if let Step::Ask(q) = step {
                    self.step_done("");
                    return Ok(format!("{q} Say it again with the answer."));
                }
                // files: moved or listed straight, with no mouse, and every move kept so Undo puts it back exactly
                if matches!(step, Step::List(_) | Step::Move { .. }) {
                    let r = match step {
                        Step::List(f) => files::list(f, &home).map(|l| {
                            listed.push(l);
                            if listed.len() > 2 {
                                listed.remove(0);
                            }
                        }),
                        Step::Move { files: fs, to } => {
                            let (m, r) = files::move_files(fs, to, &home);
                            job.moved.moves.extend(m.moves);
                            job.moved.made.extend(m.made);
                            r
                        }
                        _ => Ok(()),
                    };
                    match r {
                        Ok(()) => {
                            job.actions += 1;
                            self.change(|v| v.actions += 1);
                            self.step_done("straight, no mouse");
                            done_lines.push(words);
                        }
                        Err(e) => {
                            self.step_bad(&e);
                            done_lines.push(format!("Tried: {words} \u{2014} it didn't work ({e})"));
                            failed = true;
                            break;
                        }
                    }
                    continue;
                }
                if let Some(risk) = act::step_risk(step, &s) {
                    if !self.ask(risk, job)? {
                        self.step_bad("you said no");
                        return Ok(if matches!(step, Step::Keys(_)) || matches!(step, Step::Press(_)) { "Didn't send. Nothing went.".into() } else { "Stopped. Nothing changed.".into() });
                    }
                }
                match perform(step, &s) {
                    Ok(Looked::Yes) => {
                        want_look = true;
                        self.step_done("needs a picture next");
                    }
                    Ok(Looked::No) => {
                        job.actions += 1;
                        self.change(|v| v.actions += 1);
                        self.step_done(&format!("{how}{}", if think > 0.05 { format!(", thought {think:.1} s") } else { String::new() }));
                        done_lines.push(words);
                    }
                    Err(e) => {
                        self.step_bad(&e);
                        done_lines.push(format!("Tried: {words} \u{2014} it didn't work ({e})"));
                        want_look = true;
                        failed = true;
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(p.speed.gap_ms()));
            }
            if t.done && !failed {
                return Ok(if said.is_empty() { "Done".into() } else { said });
            }
            if t.steps.is_empty() && !want_look && !failed {
                return Ok(if said.is_empty() { "Done".into() } else { said });
            }
        }
        Err("That took more steps than this speed allows. Try Careful, or say it in smaller parts.".into())
    }

    fn finish(self: &Arc<Self>, mut job: Job, result: Result<String, String>, p: &Prefs) {
        // a stop by your own hands says so
        let result = match (result, crate::hands::stopped_by()) {
            (Ok(s), Some(why)) if s.starts_with("Stopped") => Ok(crate::hands::words(why).to_string()),
            (r, _) => r,
        };
        crate::hands::end();
        act::finish();
        let secs = lock(&self.started).map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0);
        job.secs = secs;
        let (phase, said, outcome) = match &result {
            Ok(s) => (Phase::Done, s.clone(), if s.starts_with("Stopped") || s.starts_with("Didn't") { "stopped".to_string() } else { "finished".to_string() }),
            Err(e) => (Phase::Problem, e.clone(), e.clone()),
        };
        job.did = match &result {
            Ok(s) if outcome == "finished" => {
                let words: Vec<String> = self.view().steps.iter().filter(|l| l.mark == Mark::Ok).map(|l| l.text.clone()).collect();
                if words.is_empty() { s.clone() } else { words.join(", ") }
            }
            Ok(s) => s.clone(),
            Err(e) => e.clone(),
        };
        job.outcome = outcome.clone();
        if outcome == "finished" {
            *lock(&self.last) = (job.asked.clone(), job.did.clone());
        }
        let fix = if phase == Phase::Problem { fix_for(&said) } else { None };
        let _ = history::add(job);
        self.change(|v| {
            v.phase = phase;
            v.said = said.clone();
            v.fix = fix;
            v.in_control = false;
            v.ask = None;
            v.secs = secs;
            for l in v.steps.iter_mut().filter(|l| l.mark == Mark::Now) {
                l.mark = Mark::Ok;
            }
        });
        *lock(&self.started) = None;
        self.busy.store(false, Ordering::SeqCst);
        if phase == Phase::Done && p.say_done {
            voice::say("Done");
        }
        // the bar hides itself a few seconds after "done"
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(if phase == Phase::Done { 4 } else { 12 }));
            if !me.busy.load(Ordering::SeqCst) && lock(&me.rec).is_none() && matches!(me.view().phase, Phase::Done | Phase::Problem) {
                me.change(|v| v.phase = Phase::Hidden);
            }
        });
    }

    /// Plays a game until the goal is met or you take over.
    fn play(self: &Arc<Self>, name: &str, goal: &str) {
        self.busy.store(true, Ordering::SeqCst);
        self.stop.store(false, Ordering::SeqCst);
        crate::hands::start(self.stop.clone());
        *lock(&self.started) = Some(Instant::now());
        let p = prefs::load();
        let mut job = Job { at: hearth_ui::time::now(), asked: goal.into(), ..Default::default() };
        let games = game::list();
        let result = if !p.games {
            Err("Playing games is off. Settings › Hearth Pilot › Play games.".to_string())
        } else {
            match game::find(&games, name) {
                None => Err(format!("I couldn't find \u{201c}{}\u{201d} among your games.", name.trim_start_matches("play ").trim())),
                Some(g) => {
                    job.game = g.name.clone();
                    self.change(|v| {
                        *v = View { phase: Phase::Playing, heard: goal.into(), brain: brain_label(&p), in_control: true, ..Default::default() };
                    });
                    let me = self.clone();
                    // you take over by touching your controller (Guide+B also works)
                    let stop = self.stop.clone();
                    let quiet_until = Instant::now() + Duration::from_secs(3);
                    let quit = Arc::new(AtomicBool::new(false));
                    crate::pad::watch(quit.clone(), Arc::new(move |_n, t| {
                        if Instant::now() > quiet_until && crate::pad::is_real_touch(t) {
                            stop.store(true, Ordering::SeqCst);
                        }
                    }));
                    let r = game::play(g, goal, &self.stop, &|live| {
                        let l = live.clone();
                        me.change(|v| v.game = Some(l));
                    });
                    quit.store(true, Ordering::SeqCst);
                    r.map(|(said, live)| {
                        job.cost = live.cost;
                        job.actions = live.turns;
                        said
                    })
                }
            }
        };
        self.finish(job, result, &p);
    }
}

enum Looked {
    Yes,
    No,
}

/// A step in words, for the steps list ("Pressed Install").
pub fn step_words(step: &Step, s: &Screen) -> String {
    let name = |n: usize| s.elements.iter().find(|e| e.id == n).map(|e| if e.name.is_empty() { format!("{} {n}", e.role) } else { format!("\u{201c}{}\u{201d}", e.name) }).unwrap_or_else(|| format!("number {n}"));
    match step {
        Step::Open(a) => format!("Open {a}"),
        Step::Press(n) => format!("Press {}", name(*n)),
        Step::ClickAt(..) => "Click the spot it found".into(),
        Step::Type { text, into } => match into {
            Some(n) => format!("Type \u{201c}{}\u{201d} in {}", text.chars().take(40).collect::<String>(), name(*n)),
            None => format!("Type \u{201c}{}\u{201d}", text.chars().take(40).collect::<String>()),
        },
        Step::Keys(k) => format!("Press {k}"),
        Step::Scroll { down, .. } => format!("Scroll {}", if *down { "down" } else { "up" }),
        Step::Window { what, title } => format!("{} {}", what, if title.is_empty() { "the window in front" } else { title }),
        Step::Wait(ms) => format!("Wait {:.1} s", *ms as f64 / 1000.0),
        Step::Look => "Look at the screen".into(),
        Step::Ask(q) => q.clone(),
        Step::List(f) => format!("Look in {f}"),
        Step::Move { files, to } => format!("Move {} to {to}", if files.len() == 1 { files[0].rsplit('/').next().unwrap_or("a file").to_string() } else { format!("{} files", files.len()) }),
    }
}

fn perform(step: &Step, s: &Screen) -> Result<Looked, String> {
    match step {
        Step::Open(a) => act::open(a),
        Step::Press(n) => act::press(s, *n),
        Step::ClickAt(x, y) => act::click_at(*x, *y),
        Step::Type { into, text } => act::type_into(s, *into, text),
        Step::Keys(k) => act::keys(k),
        Step::Scroll { down, amount } => act::scroll(*down, *amount),
        Step::Window { what, title } => act::window(what, title),
        Step::Wait(ms) => {
            std::thread::sleep(Duration::from_millis(*ms));
            Ok(())
        }
        Step::Look => return Ok(Looked::Yes),
        Step::Ask(_) | Step::List(_) | Step::Move { .. } => Ok(()),
    }
    .map(|_| Looked::No)
}

fn nums(s: &Screen) -> Vec<Num> {
    s.elements.iter().filter(|e| e.can_press || e.can_type).filter_map(|e| e.place.map(|p| Num { n: e.id, place: p, from_picture: false, name: e.name.clone(), role: see::role_words(&e.role).to_string() })).collect()
}

/// A button that fixes a problem, by what the problem says.
pub fn fix_for(said: &str) -> Option<(String, String)> {
    if said.contains("Claude account") || said.contains("signed in to Claude") || said.contains("didn't accept the key") {
        return Some(("Open Settings".into(), "settings".into()));
    }
    if said.contains("Play games") || said.contains("hearing") || said.contains("Ithil isn't set up") {
        return Some(("Open Settings".into(), "settings".into()));
    }
    Some(("Try again".into(), "again".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yes_and_no_by_voice() {
        assert_eq!(yes_or_no("Yes, send it"), Some(true));
        assert_eq!(yes_or_no("no don't send"), Some(false));
        assert_eq!(yes_or_no("hmm what"), None);
        assert_eq!(yes_or_no("Okay."), Some(true));
    }

    #[test]
    fn problems_get_a_button() {
        assert_eq!(fix_for("Hearth Pilot isn't signed in to Claude yet. Settings › Claude account.").unwrap().1, "settings");
        assert_eq!(fix_for("Claude is busy right now.").unwrap().1, "again");
    }

    #[test]
    fn steps_read_in_words() {
        let s = Screen { found: true, elements: vec![see::Element { id: 6, role: "button".into(), name: "Install".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(step_words(&Step::Press(6), &s), "Press \u{201c}Install\u{201d}");
        assert_eq!(step_words(&Step::Press(9), &s), "Press number 9");
        assert_eq!(brain_label(&Prefs::default()), "Balanced speed · Claude Haiku for quick steps");
    }
}
