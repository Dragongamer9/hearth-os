//! Hearth PC Remote Play (hearth-pc-remote-play): play your own PCs from anywhere, Moonlight-style, with no PIN
//! between your own devices. A Hearth Store app. Built exactly to the approved mockups (docs/mockups/pc-remote-play,
//! checklist docs/mockups/checklists/pc-remote-play.md). On the desktop it's a window (desk.rs); in Game Mode on the
//! Ally it's the Game Mode pages (ally.rs).
//!
//! Light at rest: nothing polls. Your PCs are asked for when the app opens and on Refresh; a PC's games when its page
//! opens. Only a live stream has timers. Opening the app or a page writes none of your settings.

mod ally;
mod desk;
mod look;
mod pad;
mod video;

use hearth_ui::app::{self, win};
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::widget::image;
use iced::{window, Subscription, Task};
use prp::link::{self, Device, PcGame, Remote};
use prp::plan::{self, Want};
use prp::spad::Nav;
use prp::stream::{self, Event as SEv, Stats, Step, What};
use prp::prefs;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Pcs,
    Games,
    Connecting,
    Stream,
    Settings,
    Trouble,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Load<T> {
    Idle,
    Loading,
    Ready(T),
    Failed(String),
}

/// Where this device is and how (board 1's Right now).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Net {
    /// "wifi", "ethernet" or "".
    pub kind: String,
    pub name: String,
    pub metered: bool,
}

/// Tailscale here: on, and the account (shortened as the mockups show it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ts {
    pub on: bool,
    pub account: String,
    /// Your other devices on Tailscale (merged with Hearth Link's list: link::merge_tailscale).
    pub peers: Vec<link::TsPeer>,
}

/// A stream being set up (board 3).
#[derive(Debug, Clone)]
pub struct Conn {
    pub pc: String,
    pub game: String,
    pub lan: bool,
    pub waking: bool,
    pub found: Option<(bool, u32)>,
    pub paired: Option<bool>,
    /// The PIN to type on that PC, when Hearth Link couldn't hand it over.
    pub pin: Option<String>,
    pub starting: u8,
    pub picture: Option<(u32, u32, u32, &'static str)>,
    pub since: Instant,
}

/// One button of My PCs' "Your TV": play this PC on that TV.
#[derive(Debug, Clone, PartialEq)]
pub struct TvPlay {
    pub tv: String,
    pub tv_name: String,
    pub pc: String,
    pub pc_name: String,
}

/// The PCs My PCs lists (not phones, tablets, TVs, the truck or watches; not a friend's).
pub fn pcs_of(v: &[Device]) -> Vec<&Device> {
    let mut l: Vec<&Device> = v.iter().filter(|d| !matches!(d.kind.as_str(), "phone" | "tablet" | "tv" | "truck" | "watch")).filter(|d| d.relation != "friend").collect();
    l.sort_by_key(|d| (!d.online, d.last_seen == 0, d.relation != "mine", d.name.to_lowercase()));
    l
}

/// Your screens that play your PCs (Hearth TV, kind "tv"; Hearth Truck, kind "truck"): your own Hearth Link devices
/// only (not a Tailscale-only one, not a family member's), the ones that are on first, then by name.
pub fn screens_of(v: &[Device]) -> Vec<&Device> {
    let mut l: Vec<&Device> = v.iter().filter(|d| matches!(d.kind.as_str(), "tv" | "truck") && d.relation == "mine" && !d.id.starts_with("ts:")).collect();
    l.sort_by_key(|d| (!d.online, d.kind != "tv", d.name.to_lowercase()));
    l
}

/// The heading over My PCs' screens: "Your TV", "Your truck" or "Your TV and truck".
pub fn screens_title(kinds: &[&str]) -> &'static str {
    match (kinds.contains(&"tv"), kinds.contains(&"truck")) {
        (true, true) => "Your TV and truck",
        (false, true) => "Your truck",
        _ => "Your TV",
    }
}

/// My PCs' TV buttons: for each TV that's on, the picked PC (when it's on and your own; a family member's PC isn't
/// sent to your TV) and this device (when it lets your devices play on it).
pub fn tv_plays_of(tvs: &[&Device], picked: Option<&Device>, me_id: &str, me: &str, this_on: bool) -> Vec<TvPlay> {
    let mut out = Vec::new();
    let picked = picked.filter(|d| d.online && d.relation == "mine" && !d.id.starts_with("ts:"));
    for tv in tvs.iter().filter(|t| t.online) {
        if let Some(d) = picked {
            out.push(TvPlay { tv: tv.id.clone(), tv_name: tv.name.clone(), pc: d.id.clone(), pc_name: d.name.clone() });
        }
        if !me_id.is_empty() && this_on {
            out.push(TvPlay { tv: tv.id.clone(), tv_name: tv.name.clone(), pc: me_id.to_string(), pc_name: if me.is_empty() { "This PC".into() } else { me.to_string() } });
        }
    }
    out
}

/// One step of "Can't reach" (board 6): its title, what was found, and whether it's fine, needs you, or wasn't checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub title: String,
    pub line: String,
    /// 0 fine, 1 needs you, 2 not checked yet.
    pub state: u8,
}

/// This PC's own remote play (Settings › This PC): Sunshine for your own devices, and the screen dark while you play.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThisPc {
    pub known: bool,
    pub on: bool,
    pub screen_off: bool,
}

pub struct App {
    /// Edit layout (Blocks, as in Hearth's other apps) and what it keeps.
    pub describe: hearth_ui::describe::Describe,
    pub ally: bool,
    pub page: Page,
    pub prefs: prefs::Prefs,
    pub me: String,
    /// This device's Hearth Link id (Play this PC on your TV).
    pub me_id: String,
    pub ts: Ts,
    pub net: Net,
    pub devices: Load<Vec<Device>>,
    /// The picked PC (its Hearth Link id).
    pub pick: String,
    pub remote: HashMap<String, Remote>,
    /// Each PC's round trip (ms) from here, by Tailscale's own ping, asked when its card shows.
    pub rtt: HashMap<String, u32>,
    /// The most the PC sent down to this network in a stream (Mbps), by network name, kept in the cache (not a
    /// setting): Right now's "about N Mbps down from the PC".
    pub lines: HashMap<String, u32>,
    peak_kbps: u32,
    pub games: HashMap<String, Load<Vec<PcGame>>>,
    pub art: HashMap<String, image::Handle>,
    /// Games' store chip: "all", "steam", "epic", "gog", "retro", "week".
    pub chip: String,
    /// "last" or "name".
    pub sort: String,
    pub search: String,
    pub searching: bool,
    pub focus: usize,
    pub ring: bool,
    pub conn: Option<Conn>,
    pub ask: Option<stream::Ask>,
    pub frame: Option<image::Handle>,
    pub still: Option<image::Handle>,
    pub stats: Stats,
    pub bar: bool,
    /// The bar was asked for (Guide, or Ctrl+Alt+Shift+Q): this device's mouse is let go and shown until it closes.
    pub bar_asked: bool,
    /// What the PC says about its pointer (stream::Event::Pointer).
    pub pc_game: Option<bool>,
    /// What's played is the PC's desktop (Auto starts as Desktop there, as Games in a game).
    pub desktop: bool,
    pub bar_gen: u64,
    pub stats_on: bool,
    pub menu: bool,
    pub menu_focus: usize,
    pub mouse_on: bool,
    pub touch_mouse: bool,
    pub full: bool,
    pub trouble: Option<(String, Vec<Check>, String)>,
    /// The step the last try failed at (1 reaching the PC, 2 letting this device in, 3 starting, 4 the picture, 5 the
    /// sound, 6 the controls); 0 when none.
    pub fail_step: u8,
    pub this_pc: ThisPc,
    pub note: Option<String>,
    pub size: (f32, f32),
    pub last_pos: Option<(f32, f32)>,
    pub allocating: bool,
    pub next_frame: Option<image::Handle>,
    /// The newest frame for the graphics card's own picture (video.rs; the image widget only without it).
    pub video: Option<std::sync::Arc<video::Pic>>,
    frame_n: u64,
    /// When the frame being loaded (and the one waiting after it) were handed over: Stats › Latency's "show".
    pending_made: Option<Instant>,
    next_made: Option<Instant>,
    shown: Option<Alloc>,
    pub show: Vec<String>,
    /// Settings' open drop-down ("size", "codec", "sound").
    pub dd: Option<&'static str>,
    /// Pages coming in, lists opening (hearth-ui's motion: frames only while something moves).
    pub motion: hearth_ui::motion::Motion,
    /// CI's pictures: Play once the PC's games are known (so it starts the last-played game).
    autoplay: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Key(KEvent),
    Pad(pad::Button),
    Input(iced::Event),
    Ev((u64, SEv)),
    Drag,
    Max,
    Min,
    Close,
    Resize(window::Direction),
    Go(Page),
    Tab(i32),
    Focus(usize),
    Booted(Result<link::Status, String>, Ts, Net, ThisPc),
    Refresh,
    Pick(String),
    Remote(String, Result<Remote, String>),
    Rtt(String, Option<u32>),
    Games(String, Result<Vec<PcGame>, String>),
    Art(String, Option<Vec<u8>>),
    Play(What, bool),
    PlayLast,
    Wake(String),
    /// Hearth Store's Updates page (an old Hearth Link: its update is there).
    OpenStore,
    Woke(String, Result<(), String>),
    /// Your TV plays a PC (docs/HEARTH-STREAM.md, "Playing on the TV"): the TV, then the PC.
    ToTv(TvPlay),
    ToTvSent(TvPlay, Result<(), String>),
    Cancel,
    End,
    Tick,
    Set(&'static str, Value),
    Dd(Option<&'static str>),
    Frame(Instant),
    Quality(&'static str),
    Chip(String),
    Sort,
    Search(String),
    SearchToggle,
    Keyboard,
    MouseToggle,
    MousePlace(Option<prp::grab::Place>),
    MicToggle,
    StatsToggle,
    TouchToggle,
    Menu,
    FullScreen,
    BarHide(u64),
    CheckAgain,
    SendLogs,
    Sent(bool),
    Message,
    ThisPcSet(&'static str, bool),
    ThisPcGot(ThisPc),
    Size(f32, f32),
    Allocated(image::Handle, Alloc),
    None,
}

/// A frame's place in the renderer's memory, kept while it's on screen.
#[derive(Clone)]
pub struct Alloc(std::sync::Arc<std::sync::Mutex<Option<image::Allocation>>>);

impl std::fmt::Debug for Alloc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Alloc")
    }
}

pub const SEARCH_ID: &str = "prp-search";

// ------------------------------------------------------------------ small helpers
fn spawn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("prp-work".into()).spawn(move || {
        let _ = tx.send(work());
    });
    async move { rx.await.ok() }
}

fn work<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, then: impl Fn(T) -> Msg + Send + 'static) -> Task<Msg> {
    Task::perform(spawn(f), move |r| match r {
        Some(v) => then(v),
        None => Msg::None,
    })
}

fn after(ms: u64, m: Msg) -> Task<Msg> {
    Task::perform(hearth_ui::run::after(ms), move |_| m.clone())
}

/// Game Mode (gamescope) or a desktop window.
fn game_mode() -> bool {
    app::flag("--game-mode")
        || std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_lowercase().contains("gamescope")).unwrap_or(false)
}

/// Runs a program with a time limit (seconds); its stdout, or "" when it failed.
fn output(cmd: &[&str], secs: u64) -> String {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let Some((p, args)) = cmd.split_first() else { return String::new() };
    let Ok(mut child) = Command::new(p).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return String::new() };
    // Read while it runs (the owner, Dec 3: a PC that was on showed as asleep): `tailscale status --json` can be bigger
    // than a pipe holds, and waiting for it to finish before reading left both waiting until the time ran out.
    let mut out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        s
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return reader.join().unwrap_or_default(),
            Ok(None) if start.elapsed() < Duration::from_secs(secs) => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return String::new();
            }
        }
    }
}

fn fixture() -> Option<Value> {
    let p = prp::fixture()?;
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// This device's network (NetworkManager).
fn read_net() -> Net {
    if let Some(f) = fixture() {
        return Net { kind: f["net"]["kind"].as_str().unwrap_or("wifi").into(), name: f["net"]["name"].as_str().unwrap_or("").into(), metered: f["net"]["metered"] == true };
    }
    let mut n = Net::default();
    let devs = output(&["nmcli", "-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"], 5);
    let Some(line) = devs.lines().find(|l| l.contains(":connected:")) else { return n };
    let f: Vec<&str> = line.split(':').collect();
    let dev = f.first().copied().unwrap_or("");
    n.kind = f.get(1).copied().unwrap_or("").to_string();
    n.name = f.get(3).copied().unwrap_or("").to_string();
    n.metered = output(&["nmcli", "-t", "-g", "GENERAL.METERED", "device", "show", dev], 5).trim().starts_with("yes");
    n
}

/// Tailscale here (its own CLI, read only): on, and the account as "name@".
fn read_ts() -> Ts {
    if let Some(f) = fixture() {
        return Ts { on: f["tailscale"]["on"] != false, account: f["tailscale"]["account"].as_str().unwrap_or("").into(), peers: Vec::new() };
    }
    let v: Value = serde_json::from_str(&output(&["tailscale", "status", "--json"], 6)).unwrap_or(Value::Null);
    let (on, account, peers) = link::parse_tailscale(&v);
    Ts { on, account, peers }
}

/// The PC's remote-desktop helper: the Hearth Store's Mantel copy when hearth-part allows it, else the built-in one.
fn remote_helper() -> String {
    let built = hearth_ui::run::shell_dir();
    let tool = std::env::var("HEARTH_PART_TOOL").unwrap_or_else(|_| "/usr/libexec/hearth/hearth-part".into());
    let pick = output(&[&tool, "path", "mantel", &built.to_string_lossy()], 5);
    let dir = PathBuf::from(pick.trim());
    let store = dir.join("hearth-remote-desktop");
    if !pick.trim().is_empty() && store.is_file() {
        return store.to_string_lossy().to_string();
    }
    built.join("hearth-remote-desktop").to_string_lossy().to_string()
}

fn read_this_pc() -> ThisPc {
    if let Some(f) = fixture() {
        return ThisPc { known: true, on: f["thisPc"]["on"] == true, screen_off: f["thisPc"]["screenOff"] == true };
    }
    let out = output(&["python3", &remote_helper(), "status"], 15);
    let v: Value = out.lines().last().and_then(|l| serde_json::from_str(l).ok()).unwrap_or(Value::Null);
    if v.is_null() {
        return ThisPc::default();
    }
    ThisPc { known: true, on: v["on"] == true, screen_off: v["screenOff"] == true }
}

fn boot() -> (Result<link::Status, String>, Ts, Net, ThisPc) {
    (link::status(), read_ts(), read_net(), read_this_pc())
}

/// Steam's header art for a game (its public picture), kept in ~/.cache/hearth/pc-remote-play/art/.
fn steam_art(app: String) -> Option<Vec<u8>> {
    if !app.chars().all(|c| c.is_ascii_digit()) || app.is_empty() {
        return None;
    }
    if let Some(f) = prp::fixture() {
        return std::fs::read(f.parent()?.join(format!("art-{app}.jpg"))).ok();
    }
    let dir = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| prp::home().join(".cache")).join("hearth/pc-remote-play/art");
    let file = dir.join(format!("{app}.jpg"));
    if let Ok(b) = std::fs::read(&file) {
        return Some(b);
    }
    let url = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app}/header.jpg");
    let r = ureq::get(&url).timeout(Duration::from_secs(10)).call().ok()?;
    let mut b = Vec::new();
    use std::io::Read;
    r.into_reader().take(4 << 20).read_to_end(&mut b).ok()?;
    if b.len() < 1000 {
        return None;
    }
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&file, &b);
    Some(b)
}

// ------------------------------------------------------------------ the app
impl App {
    fn new() -> (App, Task<Msg>) {
        let page = match app::arg("--page").as_deref() {
            Some("games") => Page::Games,
            Some("connecting") => Page::Connecting,
            Some("stream") => Page::Stream,
            Some("settings") => Page::Settings,
            Some("trouble") => Page::Trouble,
            _ => Page::Pcs,
        };
        let show: Vec<String> = app::arg("--show").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
        let still = prp::fixture().and_then(|f| f.parent().map(|d| image::Handle::from_path(d.join("stream-frame.jpg"))));
        let a = App {
            describe: hearth_ui::describe::Describe::new("pc-remote-play", "Hearth PC Remote Play").with_pages(desk::BLOCKS).with_kit(&desk::KIT),
            ally: game_mode(),
            page,
            prefs: prefs::load(),
            me: String::new(),
            me_id: String::new(),
            ts: Ts::default(),
            net: Net::default(),
            devices: Load::Loading,
            pick: String::new(),
            remote: HashMap::new(),
            rtt: HashMap::new(),
            lines: read_lines(),
            peak_kbps: 0,
            games: HashMap::new(),
            art: HashMap::new(),
            chip: "all".into(),
            sort: "last".into(),
            search: String::new(),
            searching: false,
            focus: 0,
            ring: true,
            conn: None,
            ask: None,
            frame: None,
            still,
            stats: Stats::default(),
            bar: true,
            bar_gen: 0,
            bar_asked: false,
            pc_game: None,
            desktop: true,
            stats_on: false,
            menu: false,
            menu_focus: 0,
            mouse_on: true,
            touch_mouse: true,
            full: false,
            trouble: None,
            fail_step: 0,
            this_pc: ThisPc::default(),
            note: None,
            size: (1920.0, 1080.0),
            last_pos: None,
            allocating: false,
            next_frame: None,
            video: None,
            frame_n: 0,
            pending_made: None,
            next_made: None,
            shown: None,
            show,
            autoplay: false,
            dd: None,
            // CI's pictures show each page as it rests.
            motion: if prp::fixture().is_some() { hearth_ui::motion::Motion::still() } else { hearth_ui::motion::Motion::new() },
        };
        (a, work(boot, |(s, t, n, p)| Msg::Booted(s, t, n, p)))
    }

    pub fn shows(&self, what: &str) -> bool {
        self.show.iter().any(|s| s == what)
    }

    /// Your PCs: yours first (on before sleeping before offline), then family members' that let you play.
    pub fn pcs(&self) -> Vec<&Device> {
        let Load::Ready(v) = &self.devices else { return Vec::new() };
        pcs_of(v)
    }

    /// Your Hearth TVs and Hearth Truck (Hearth Link devices that said they're a TV or the truck's head unit), on
    /// first: each plays your PCs with its own Hearth Stream player.
    pub fn tvs(&self) -> Vec<&Device> {
        let Load::Ready(v) = &self.devices else { return Vec::new() };
        screens_of(v)
    }

    /// The TV buttons on My PCs, in the order the controller reaches them: for each TV that's on, the picked PC (when
    /// it's on and your own) and this device (when it lets your devices play on it).
    pub fn tv_plays(&self) -> Vec<TvPlay> {
        tv_plays_of(&self.tvs(), self.picked(), &self.me_id, &self.me, self.this_pc.on)
    }

    /// Where the TV buttons start in My PCs' focus order (after Play, Desktop, Big Picture and your other PCs).
    pub fn tv_focus_base(&self) -> usize {
        3 + self.pcs().len().saturating_sub(1)
    }

    pub fn picked(&self) -> Option<&Device> {
        let l = self.pcs();
        l.iter().find(|d| d.id == self.pick).copied().or(l.first().copied())
    }

    pub fn power(&self, d: &Device) -> Power {
        if d.online {
            Power::On
        } else if d.last_seen > 0 && prp::now().saturating_sub(d.last_seen) < 14 * 86_400 {
            Power::Sleeping
        } else {
            Power::Off
        }
    }

    pub fn games_of(&self, id: &str) -> Option<&Vec<PcGame>> {
        match self.games.get(id) {
            Some(Load::Ready(v)) => Some(v),
            _ => None,
        }
    }

    /// The picked PC's games as Games shows them (its chip, sort and search).
    pub fn shown_games(&self) -> Vec<&PcGame> {
        let Some(d) = self.picked() else { return Vec::new() };
        let Some(all) = self.games_of(&d.id) else { return Vec::new() };
        let week = prp::now().saturating_sub(7 * 86_400);
        let q = self.search.to_lowercase();
        let mut l: Vec<&PcGame> = all
            .iter()
            .filter(|g| match self.chip.as_str() {
                "all" => true,
                "week" => g.last_played >= week,
                "retro" => g.store == "retro" || g.store == "beacon",
                s => g.store == s,
            })
            .filter(|g| q.is_empty() || g.title.to_lowercase().contains(&q))
            .collect();
        if self.sort == "name" {
            l.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        }
        l
    }

    /// What a stream from here would ask for, at home or away (board 1's Right now, board 2's How it plays).
    pub fn want(&self, away: bool, full: bool) -> Want {
        let s = if self.ally { (1280, 800, 60) } else { (self.size.0.max(1280.0) as u32, self.size.1.max(720.0) as u32, 60) };
        let s = screen_size().unwrap_or(s);
        plan::want(&self.prefs, s, away, full)
    }

    pub fn last_played(&self) -> Option<&PcGame> {
        let d = self.picked()?;
        self.games_of(&d.id)?.iter().filter(|g| g.last_played > 0).max_by_key(|g| g.last_played)
    }
}

fn lines_file() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| prp::home().join(".cache")).join("hearth/pc-remote-play/lines.json")
}

fn read_lines() -> HashMap<String, u32> {
    if let Some(f) = fixture() {
        return f["lines"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_u64()? as u32))).collect()).unwrap_or_default();
    }
    std::fs::read(lines_file()).ok().and_then(|b| serde_json::from_slice::<HashMap<String, u32>>(&b).ok()).unwrap_or_default()
}

fn write_lines(l: &HashMap<String, u32>) {
    let f = lines_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = f.with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_vec(l).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(tmp, f);
    }
}

/// The round trip to a PC: over the Hearth network (a `.hearth` name or 10.77 address, docs/TAILSCALE-MOVE.md) a plain
/// ping; else Tailscale's own ping while it's there, then a plain ping when Tailscale is off.
fn ping(host: &str) -> Option<u32> {
    if let Some(f) = fixture() {
        return f["rtt"].as_u64().map(|v| v as u32);
    }
    let h = host.split(':').next().unwrap_or(host);
    if !h.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) {
        return None;
    }
    if !on_hearth_network(h) {
        if let Some(ms) = parse_ping(&output(&["tailscale", "ping", "-c", "1", "--timeout", "3s", h], 6)) {
            return Some(ms);
        }
    }
    parse_plain_ping(&output(&["ping", "-c", "1", "-W", "3", h], 6))
}

/// A `.hearth` name or a Hearth network address (10.77.0.0/16).
pub fn on_hearth_network(h: &str) -> bool {
    let h = h.trim_end_matches('.').to_ascii_lowercase();
    h.ends_with(".hearth") || h.parse::<std::net::Ipv4Addr>().map(|a| a.octets()[..2] == [10, 77]).unwrap_or(false)
}

/// "64 bytes from 10.77.0.1: icmp_seq=1 ttl=64 time=18.4 ms" → 18.
pub fn parse_plain_ping(out: &str) -> Option<u32> {
    let i = out.find("time=")?;
    let ms: String = out[i + 5..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    ms.parse::<f32>().ok().map(|v| v.round() as u32)
}

/// "pong from pc (100.64.1.2) via 192.168.1.20:41641 in 18ms" → 18.
pub fn parse_ping(out: &str) -> Option<u32> {
    let i = out.rfind(" in ")?;
    let rest = &out[i + 4..];
    let ms: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    ms.parse::<f32>().ok().map(|v| v.round() as u32)
}

/// This screen's size and rate (the window's monitor; wlr-randr on labwc, else none: the window's size is used).
fn screen_size() -> Option<(u32, u32, u32)> {
    if let Ok(v) = std::env::var("HEARTH_PRP_SCREEN") {
        let p: Vec<u32> = v.split('x').filter_map(|x| x.parse().ok()).collect();
        return (p.len() == 3).then(|| (p[0], p[1], p[2]));
    }
    static SCREEN: std::sync::OnceLock<Option<(u32, u32, u32)>> = std::sync::OnceLock::new();
    *SCREEN.get_or_init(|| {
        let v: Value = serde_json::from_str(&output(&["wlr-randr", "--json"], 3)).ok()?;
        let o = v.as_array()?.iter().find(|o| o["enabled"] == true)?;
        let m = o["modes"].as_array()?.iter().find(|m| m["current"] == true)?;
        Some((m["width"].as_u64()? as u32, m["height"].as_u64()? as u32, m["refresh"].as_f64()?.round() as u32))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    On,
    Sleeping,
    Off,
}

/// A PC that answers is on (the real state, red flag 18): Hearth Link and Tailscale's names don't always match.
fn mark_on(a: &mut App, id: &str) {
    let host = a.remote.get(id).map(|r| r.host.clone()).unwrap_or_default();
    if let Load::Ready(v) = &mut a.devices {
        *v = link::answered(std::mem::take(v), id, &host, prp::now());
    }
}

/// Your own PCs that look off or asleep are asked once whether they answer (in the background; an answer marks
/// them on, no answer leaves them as they are).
fn ask_quiet(a: &App) -> Vec<Task<Msg>> {
    a.pcs()
        .into_iter()
        .filter(|d| !d.online && d.relation == "mine" && !d.id.starts_with("ts:") && !a.remote.contains_key(&d.id))
        .map(|d| {
            let id = d.id.clone();
            work(move || (id.clone(), link::remote(&id)), |(i, r)| Msg::Remote(i, r))
        })
        .collect()
}

fn go(a: &mut App, p: Page) -> Task<Msg> {
    if a.page != p {
        a.motion.restart("page", 0.0, 1.0, hearth_ui::motion::NORMAL);
    }
    a.page = p;
    a.focus = 0;
    a.menu = false;
    let mut t = Vec::new();
    if let Some(d) = a.picked().cloned() {
        if matches!(p, Page::Pcs | Page::Games) && d.online {
            if !a.games.contains_key(&d.id) {
                t.push(load_games(a, &d.id, false));
            }
            if !a.remote.contains_key(&d.id) {
                let id = d.id.clone();
                t.push(work(move || (id.clone(), link::remote(&id)), |(i, r)| Msg::Remote(i, r)));
            }
        }
    }
    if p == Page::Settings && !a.this_pc.known {
        t.push(work(read_this_pc, Msg::ThisPcGot));
    }
    Task::batch(t)
}

fn load_games(a: &mut App, id: &str, refresh: bool) -> Task<Msg> {
    a.games.insert(id.to_string(), Load::Loading);
    let id = id.to_string();
    work(move || (id.clone(), link::games(&id, refresh)), |(i, r)| Msg::Games(i, r))
}

fn step_tab(a: &mut App, d: i32) -> Task<Msg> {
    let order = [Page::Pcs, Page::Games, Page::Settings];
    let i = order.iter().position(|p| *p == a.page).unwrap_or(0) as i32;
    let n = (i + d).rem_euclid(order.len() as i32) as usize;
    go(a, order[n])
}

/// The mouse plays as in a game now: Games always, Auto while a game has the mouse on the PC (or, when the PC can't
/// tell, whenever a game was started rather than the desktop), Desktop never.
fn games_mouse(pref: &str, pc_game: Option<bool>, desktop: bool) -> bool {
    match pref {
        "games" => true,
        "desktop" => false,
        _ => pc_game.unwrap_or(!desktop),
    }
}

fn games_now(a: &App) -> bool {
    games_mouse(&a.prefs.mouse, a.pc_game, a.desktop)
}

/// update(), then the mouse is held or let go to match (a game, the guide, the bar, the stream's end).
fn update_and_mouse(a: &mut App, m: Msg) -> Task<Msg> {
    let t = update(a, m);
    let on = a.page == Page::Stream && a.mouse_on && !a.menu && !a.bar_asked;
    prp::grab::hold(on && games_now(a));
    if on && prp::grab::ask_once() {
        return Task::batch([t, window::latest().and_then(|id| window::run(id, |w| prp::grab::place_of(w))).map(Msg::MousePlace)]);
    }
    t
}

/// The bar, asked for: this device's mouse comes with it, and it stays while the mouse moves.
fn ask_bar(a: &mut App) -> Task<Msg> {
    a.bar_asked = true;
    show_bar(a)
}

fn show_bar(a: &mut App) -> Task<Msg> {
    a.bar = true;
    a.bar_gen += 1;
    after(3000, Msg::BarHide(a.bar_gen))
}

fn set_full(a: &mut App, on: bool) -> Task<Msg> {
    a.full = on;
    let mode = if on { window::Mode::Fullscreen } else { window::Mode::Windowed };
    window::latest().and_then(move |id| window::set_mode(id, mode))
}

fn play(a: &mut App, what: What, full: bool) -> Task<Msg> {
    let Some(d) = a.picked().cloned() else { return Task::none() };
    let game = match &what {
        What::Desktop => "Desktop".to_string(),
        What::BigPicture => "Steam Big Picture".to_string(),
        What::Game(id) => a.games_of(&d.id).and_then(|l| l.iter().find(|g| &g.id == id)).map(|g| g.title.clone()).unwrap_or_else(|| "the game".into()),
    };
    let away = !d.lan;
    let asleep = !d.online;
    if asleep && !d.can_wake {
        return trouble(a, &d);
    }
    let out = if a.ally { (1280, 800) } else { (a.size.0.max(640.0) as u32, a.size.1.max(360.0) as u32) };
    let ask = stream::Ask {
        id: d.id.clone(),
        pc: d.name.clone(),
        what,
        game: game.clone(),
        want: a.want(away, full),
        me: if a.me.is_empty() { "Hearth".into() } else { a.me.clone() },
        wake: asleep,
        lan: d.lan,
        out,
        controller: a.prefs.controller,
        prefer_builtin: a.ally,
    };
    a.conn = Some(Conn { pc: d.name.clone(), game, lan: d.lan, waking: asleep, found: None, paired: None, pin: None, starting: 0, picture: None, since: Instant::now() });
    a.desktop = ask.what == What::Desktop;
    a.pc_game = None;
    a.ask = Some(ask.clone());
    a.stats = Stats::default();
    a.frame = None;
    a.video = None;
    a.fail_step = 0;
    a.page = Page::Connecting;
    stream::start(ask);
    Task::none()
}

/// The Hearth Link step, when that's what stopped it (an old Hearth Link here, or the PC not paired in it).
pub fn link_check(note: Option<&str>, name: &str) -> Option<Check> {
    let n = note?;
    if n == link::OLD_LINK {
        Some(Check { title: "Hearth Link on this device is up to date".into(), line: "Older version: update Hearth Store and open it once".into(), state: 1 })
    } else if n.contains("isn't paired in Hearth Link") {
        Some(Check { title: format!("{name} is paired in Hearth Link"), line: format!("Not yet: update Hearth Store on {name} and open it once"), state: 1 })
    } else {
        None
    }
}

/// A try that reached the PC and failed later (starting, the picture, the sound, the controls) is its own step on the
/// list, saying what went wrong: never four green ticks under "Can't reach" (the owner, Dec 11: the picture's
/// "pixels in a form Hearth Stream doesn't read yet" showed as "Can't reach chris-hearth").
pub fn played_check(step: u8, why: Option<&str>) -> Option<Check> {
    let why = why?;
    let title = match step {
        3 => "Starting the stream",
        4 => "The picture",
        5 => "The sound",
        6 => "The controls",
        _ => return None,
    };
    Some(Check { title: title.into(), line: why.into(), state: 1 })
}

/// The page's title: "Couldn't play on …" once the PC was reached, "Can't reach …" before.
pub fn trouble_title(step: u8, name: &str) -> String {
    if step >= 3 { format!("Couldn't play on {name}") } else { format!("Can't reach {name}") }
}

/// The line under "Can't reach …": what the checks found, never "one needs you" over all green ones.
pub fn trouble_line(checks: &[Check]) -> String {
    match checks.iter().filter(|c| c.state == 1).count() {
        0 => "Hearth checked each step and they all look fine. Check again, or send logs so it can be looked at.".into(),
        1 => "Hearth checked each step. One needs you; the rest are fine.".into(),
        n => format!("Hearth checked each step. {n} need you."),
    }
}

/// Hearth Link answered on this device (it's what links your PCs; Tailscale isn't needed).
pub(crate) fn link_on(a: &App) -> bool {
    !a.me.is_empty()
}

/// The first two checks of board 6: how this device reaches that PC. One of your Hearth Link devices: Hearth Link
/// here, and that PC paired with it (Tailscale isn't needed and isn't asked about: the owner, Dec 5, 2026, "we have
/// had nothing but problems with Tailscale"). A PC that's only on your Tailscale: Tailscale here, and that PC on it.
fn reach_checks(link_on: bool, ts_on: bool, ts_account: &str, d: &Device, now: u64) -> Vec<Check> {
    let seen = if d.online { "On now".to_string() } else if d.last_seen > 0 { format!("Seen {}", prp::ago(d.last_seen, now)) } else { "Not seen yet".into() };
    let seen_state = if d.last_seen > 0 || d.online { 0 } else { 1 };
    if d.id.starts_with("ts:") {
        return vec![
            Check { title: "Tailscale on here".into(), line: if ts_on { if ts_account.is_empty() { "Signed in".into() } else { format!("Signed in as {ts_account}") } } else { "Off: turn on Tailscale on this device".into() }, state: if ts_on { 0 } else { 1 } },
            Check { title: format!("{} is on Tailscale", d.name), line: seen, state: seen_state },
        ];
    }
    vec![
        Check { title: "Hearth Link on here".into(), line: if link_on { "Running".into() } else { "Not running: sign out and in again, or open Hearth Store › Updates".into() }, state: if link_on { 0 } else { 1 } },
        Check { title: format!("{} is paired with this device", d.name), line: seen, state: seen_state },
    ]
}

/// Board 6: each step checked, the one that needs you with its fix.
fn trouble(a: &mut App, d: &Device) -> Task<Msg> {
    let mut l = reach_checks(link_on(a), a.ts.on, &a.ts.account, d, prp::now());
    if !d.online {
        let line = if d.can_wake {
            "Hearth can try waking it: a device at that house that's awake passes it on.".to_string()
        } else {
            "Waking needs another device at that house that's awake, like a TV box or router. Or ask someone there to press a key.".to_string()
        };
        l.push(Check { title: if d.can_wake { "It's asleep".into() } else { "It's asleep and can't be woken from away".into() }, line, state: 1 });
    } else {
        l.push(Check { title: "It's awake".into(), line: "Answering".into(), state: 0 });
    }
    let r = a.remote.get(&d.id);
    l.push(match r {
        Some(r) if r.on => Check { title: "Let my devices play on this PC".into(), line: "On".into(), state: 0 },
        Some(_) => Check { title: "Let my devices play on this PC".into(), line: format!("Off: turn it on in Settings › Remote play on {}", d.name), state: 1 },
        None => Check { title: "Let my devices play on this PC".into(), line: "Checked once it's awake".into(), state: 2 },
    });
    // The step that failed is always on the list (the owner, Dec 5: four green ticks and "one needs you").
    if let Some(c) = link_check(a.note.as_deref(), &d.name) {
        l.push(c);
    } else if let Some(c) = played_check(a.fail_step, a.note.as_deref()) {
        l.push(c);
    }
    a.trouble = Some((d.name.clone(), l, d.id.clone()));
    a.page = Page::Trouble;
    a.focus = 0;
    Task::none()
}

fn on_stream(a: &mut App, e: SEv) -> Task<Msg> {
    match e {
        SEv::Step(s) => {
            if let Some(c) = a.conn.as_mut() {
                match s {
                    Step::Waking => c.waking = true,
                    Step::Found { lan, ms, .. } => {
                        c.found = Some((lan, ms));
                        c.lan = lan;
                    }
                    Step::Paired { now } => { c.paired = Some(now); c.pin = None; }
                    Step::Pin(p) => c.pin = Some(p),
                    Step::Starting(p) => c.starting = p,
                    Step::Picture { w, h, fps, codec } => c.picture = Some((w, h, fps, codec)),
                }
            }
            Task::none()
        }
        SEv::Pointer(g) => {
            a.pc_game = g;
            Task::none()
        }
        SEv::Started => {
            a.page = Page::Stream;
            a.bar_asked = false;
            a.last_pos = None;
            a.menu = false;
            if a.ally {
                Task::none()
            } else {
                Task::batch([show_bar(a), set_full(a, true)])
            }
        }
        SEv::Frame => {
            if let Some(f) = stream::frame() {
                // With the graphics card: written into the picture's own texture in the next redraw (video.rs).
                if video::gpu() {
                    a.frame_n += 1;
                    a.video = Some(std::sync::Arc::new(video::Pic { w: f.w, h: f.h, rgba: f.rgba, n: a.frame_n, made: f.made }));
                    return Task::none();
                }
                a.video = None;
                let h = image::Handle::from_rgba(f.w, f.h, f.rgba);
                if a.allocating {
                    a.next_frame = Some(h);
                    a.next_made = Some(f.made);
                    return Task::none();
                }
                a.pending_made = Some(f.made);
                return show_frame(a, h);
            } else if a.frame.is_none() {
                a.frame = a.still.clone();
            }
            Task::none()
        }
        SEv::Stats(s) => {
            a.peak_kbps = a.peak_kbps.max(s.kbps);
            a.stats = s;
            Task::none()
        }
        SEv::Failed { why, step } => {
            a.fail_step = step;
            a.note = Some(why);
            if let Some(d) = a.picked().cloned() {
                if a.page == Page::Connecting {
                    return trouble(a, &d);
                }
            }
            Task::none()
        }
        SEv::Nav(n) => {
            if a.page != Page::Stream {
                return Task::none();
            }
            match n {
                Nav::Menu => {
                    a.menu = !a.menu;
                    a.menu_focus = 0;
                    stream::set_menu_open(a.menu);
                    if !a.ally {
                        a.menu = false;
                        stream::set_menu_open(false);
                        return update(a, Msg::Menu);
                    }
                }
                Nav::Up if a.menu => a.menu_focus = a.menu_focus.saturating_sub(1),
                Nav::Down if a.menu => a.menu_focus = (a.menu_focus + 1).min(4),
                Nav::Left | Nav::Right if a.menu && a.menu_focus == 0 => {
                    let q = ["auto", "sharper", "smoother", "low"];
                    let i = q.iter().position(|x| *x == a.prefs.quality).unwrap_or(0) as i32 + if n == Nav::Right { 1 } else { -1 };
                    return update(a, Msg::Quality(q[i.rem_euclid(q.len() as i32) as usize]));
                }
                Nav::A if a.menu => return menu_act(a),
                Nav::B if a.menu => {
                    a.menu = false;
                    stream::set_menu_open(false);
                }
                _ => {}
            }
            Task::none()
        }
        SEv::Ended => {
            if a.peak_kbps >= 1000 && !a.net.name.is_empty() {
                a.lines.insert(a.net.name.clone(), a.peak_kbps / 1000);
                write_lines(&a.lines);
            }
            a.peak_kbps = 0;
            if matches!(a.page, Page::Stream | Page::Connecting) && a.trouble.is_none() {
                a.page = Page::Pcs;
            }
            a.frame = None;
            a.video = None;
            a.menu = false;
            if a.full && !a.ally {
                return set_full(a, false);
            }
            Task::none()
        }
    }
}

fn menu_act(a: &mut App) -> Task<Msg> {
    match a.menu_focus {
        0 => Task::none(),
        1 => update(a, Msg::Keyboard),
        2 => update(a, Msg::TouchToggle),
        3 => update(a, Msg::StatsToggle),
        _ => update(a, Msg::End),
    }
}

/// iced 0.14 loads images in the background (on the graphics card): a frame is shown once it's ready for the screen,
/// so the picture never goes blank while frames keep coming (the same as Console Remote Play's and Capture Card's).
fn show_frame(a: &mut App, h: image::Handle) -> Task<Msg> {
    a.allocating = true;
    let h2 = h.clone();
    image::allocate(h).map(move |r| Msg::Allocated(h2.clone(), Alloc(std::sync::Arc::new(std::sync::Mutex::new(r.ok())))))
}

/// Your keys, mouse and touch, to the PC while streaming (the bar's own keys stay here).
fn forward(a: &mut App, e: iced::Event) -> Task<Msg> {
    use iced::mouse::{Button, Event as M, ScrollDelta};
    use stream::Send as S;
    if a.page != Page::Stream || a.menu {
        return Task::none();
    }
    let (w, h) = (a.size.0.max(1.0), a.size.1.max(1.0));
    // The bar he asked for: the mouse is his here. Moving keeps the bar; a click on the picture goes back to the game.
    if a.bar_asked && matches!(e, iced::Event::Mouse(_)) {
        return match e {
            iced::Event::Mouse(M::CursorMoved { position }) => {
                a.last_pos = Some((position.x, position.y));
                show_bar(a)
            }
            iced::Event::Mouse(M::ButtonReleased(_)) if a.last_pos.map(|p| p.1 < h - 150.0).unwrap_or(false) => update(a, Msg::Menu),
            _ => Task::none(),
        };
    }
    let at = |x: f32, y: f32| S::MouseAt { x: x.clamp(0.0, w) as i16, y: y.clamp(0.0, h) as i16, w: w as i16, h: h as i16 };
    match e {
        iced::Event::Mouse(M::CursorMoved { position }) => {
            if !a.ally && position.y < 90.0 && !a.bar {
                let t = show_bar(a);
                if a.mouse_on && !games_now(a) { stream::send(at(position.x, position.y)); }
                a.last_pos = Some((position.x, position.y));
                return t;
            }
            if a.mouse_on {
                if prp::grab::held() {
                    // its movement already goes to the PC (grab.rs)
                } else if games_now(a) {
                    if let Some((lx, ly)) = a.last_pos {
                        stream::send(S::MouseMove { dx: (position.x - lx) as i16, dy: (position.y - ly) as i16 });
                    }
                } else {
                    stream::send(at(position.x, position.y));
                }
            }
            a.last_pos = Some((position.x, position.y));
        }
        iced::Event::Mouse(M::ButtonPressed(b)) | iced::Event::Mouse(M::ButtonReleased(b)) if a.mouse_on => {
            let down = matches!(e, iced::Event::Mouse(M::ButtonPressed(_)));
            let n = match b { Button::Left => 1, Button::Middle => 2, Button::Right => 3, Button::Back => 4, Button::Forward => 5, _ => 0 };
            if n > 0 {
                stream::send(S::Button { b: n, down });
            }
        }
        iced::Event::Mouse(M::WheelScrolled { delta }) if a.mouse_on => {
            let y = match delta { ScrollDelta::Lines { y, .. } => y, ScrollDelta::Pixels { y, .. } => y / 40.0 };
            if y.abs() >= 0.5 {
                stream::send(S::Scroll(y.round().clamp(-10.0, 10.0) as i8));
            }
        }
        iced::Event::Touch(t) if a.touch_mouse => {
            use iced::touch::Event as T;
            match t {
                T::FingerPressed { position, .. } => {
                    stream::send(at(position.x, position.y));
                    stream::send(S::Button { b: 1, down: true });
                }
                T::FingerMoved { position, .. } => stream::send(at(position.x, position.y)),
                T::FingerLifted { .. } | T::FingerLost { .. } => stream::send(S::Button { b: 1, down: false }),
            }
        }
        _ => {}
    }
    Task::none()
}

fn key_to_vk(key: &Key) -> Option<i16> {
    match key {
        Key::Character(c) => stream::vk(None, c.chars().next()),
        Key::Named(n) => stream::vk(Some(&format!("{n:?}")), None),
        _ => None,
    }
}

fn mods(m: iced::keyboard::Modifiers) -> u8 {
    (if m.shift() { 0x01 } else { 0 }) | (if m.control() { 0x02 } else { 0 }) | (if m.alt() { 0x04 } else { 0 }) | (if m.logo() { 0x08 } else { 0 })
}

fn on_key(a: &mut App, ev: KEvent) -> Task<Msg> {
    if a.describe.is_editing() {
        return Task::none(); // the editor takes its own keys on the window
    }
    if a.page == Page::Stream {
        match &ev {
            KEvent::KeyPressed { key, modifiers, .. } => {
                // Ctrl+Alt+Shift+Q: the bar (and on the Ally, the quick menu).
                if modifiers.control() && modifiers.alt() && modifiers.shift() && matches!(key, Key::Character(c) if c.as_str().eq_ignore_ascii_case("q")) {
                    return update(a, Msg::Menu);
                }
                if a.menu {
                    if let Key::Named(Named::Escape) = key {
                        return update(a, Msg::Menu);
                    }
                    return Task::none();
                }
                if let Some(vk) = key_to_vk(key) {
                    stream::send(stream::Send::Key { vk, down: true, mods: mods(*modifiers) });
                }
            }
            KEvent::KeyReleased { key, modifiers, .. } => {
                if let Some(vk) = key_to_vk(key) {
                    stream::send(stream::Send::Key { vk, down: false, mods: mods(*modifiers) });
                }
            }
            _ => {}
        }
        return Task::none();
    }
    let KEvent::KeyPressed { key, modifiers, .. } = ev else { return Task::none() };
    if a.dd.is_some() {
        if let Key::Named(Named::Escape) = key {
            a.dd = None;
        }
        return Task::none();
    }
    if a.searching {
        if let Key::Named(Named::Escape | Named::Enter) = key {
            a.searching = false;
        }
        return Task::none();
    }
    match key {
        Key::Named(Named::Escape) => back(a),
        Key::Named(Named::ArrowUp) => {
            a.focus = a.focus.saturating_sub(if a.page == Page::Games { cols(a) } else { 1 });
            a.ring = true;
            Task::none()
        }
        Key::Named(Named::ArrowDown) => {
            a.focus += if a.page == Page::Games { cols(a) } else { 1 };
            a.ring = true;
            clamp_focus(a);
            Task::none()
        }
        Key::Named(Named::ArrowLeft) => {
            a.focus = a.focus.saturating_sub(1);
            Task::none()
        }
        Key::Named(Named::ArrowRight) => {
            a.focus += 1;
            clamp_focus(a);
            Task::none()
        }
        Key::Named(Named::Enter) => act(a, 0),
        Key::Named(Named::Tab) => step_tab(a, if modifiers.shift() { -1 } else { 1 }),
        _ => Task::none(),
    }
}

/// The Games grid's columns (the Ally's grid is narrower).
fn cols(a: &App) -> usize {
    if a.ally { 4 } else { 4 }
}

/// How many things the page can focus.
fn focusable(a: &App) -> usize {
    match a.page {
        Page::Pcs => a.tv_focus_base() + a.tv_plays().len(),
        Page::Games => a.shown_games().len().max(1),
        Page::Settings => SETTINGS_ROWS.len(),
        Page::Trouble => 3,
        _ => 1,
    }
}

fn clamp_focus(a: &mut App) {
    let n = focusable(a);
    if a.focus >= n {
        a.focus = n.saturating_sub(1);
    }
}

fn back(a: &mut App) -> Task<Msg> {
    match a.page {
        Page::Games | Page::Settings | Page::Trouble => go(a, Page::Pcs),
        Page::Connecting => update(a, Msg::Cancel),
        _ => Task::none(),
    }
}

/// A (0), X (1), Y (2) on the focused thing.
fn act(a: &mut App, b: u8) -> Task<Msg> {
    match (a.page, b) {
        (Page::Pcs, 0) => {
            let others: Vec<String> = a.pcs().iter().skip(1).map(|d| d.id.clone()).collect();
            if let Some(p) = a.focus.checked_sub(a.tv_focus_base()).and_then(|j| a.tv_plays().get(j).cloned()) {
                return update(a, Msg::ToTv(p));
            }
            match a.focus {
                0 => update(a, Msg::PlayLast),
                1 => update(a, Msg::Play(What::Desktop, false)),
                2 => update(a, Msg::Play(What::BigPicture, false)),
                i => match others.get(i - 3) {
                    Some(id) => update(a, Msg::Pick(id.clone())),
                    None => Task::none(),
                },
            }
        }
        (Page::Pcs, 1) => update(a, Msg::Play(What::Desktop, false)),
        (Page::Pcs, 2) => {
            if let Some(d) = a.pcs().iter().find(|d| !d.online && d.can_wake).map(|d| d.id.clone()) {
                if a.ally {
                    return update(a, Msg::Wake(d));
                }
            }
            go(a, Page::Games)
        }
        (Page::Games, 0 | 1) => {
            let id = a.shown_games().get(a.focus).map(|g| g.id.clone());
            match id {
                Some(id) => update(a, Msg::Play(What::Game(id), b == 1)),
                None => Task::none(),
            }
        }
        (Page::Games, 2) => update(a, Msg::SearchToggle),
        (Page::Settings, 0 | 1) => settings_act(a, a.focus),
        (Page::Trouble, 0) => match a.focus {
            // The first step that needs you: its own button (wake it, or open Hearth Store), else Check again.
            0 => {
                let needs = a.trouble.as_ref().and_then(|t| t.1.iter().find(|c| c.state == 1).map(|c| (c.title.clone(), c.line.clone())));
                match needs {
                    Some((title, _)) if title.starts_with("It's asleep") => {
                        let id = a.trouble.as_ref().map(|t| t.2.clone()).unwrap_or_default();
                        update(a, Msg::Wake(id))
                    }
                    Some((_, line)) if line.contains("update Hearth Store") => update(a, Msg::OpenStore),
                    _ => update(a, Msg::CheckAgain),
                }
            }
            1 => update(a, Msg::CheckAgain),
            _ => update(a, Msg::SendLogs),
        },
        (Page::Trouble, 1) => update(a, Msg::SendLogs),
        (Page::Trouble, 2) => update(a, Msg::CheckAgain),
        _ => Task::none(),
    }
}

/// Settings' rows in order (board 5): A changes the focused one (a choice moves to the next).
pub const SETTINGS_ROWS: [&str; 14] = ["size", "fps", "quality", "hdr", "codec", "lowLatency", "awayLower", "hotspotAsk", "controller", "mouse", "sound", "mic", "thisOn", "thisScreen"];

fn next_of(cur: &str, all: &[&str]) -> String {
    let i = all.iter().position(|x| *x == cur).unwrap_or(0);
    all[(i + 1) % all.len()].to_string()
}

fn settings_act(a: &mut App, i: usize) -> Task<Msg> {
    let p = a.prefs.clone();
    match SETTINGS_ROWS.get(i).copied() {
        Some("size") => update(a, Msg::Set("size", json!(next_of(&p.size, &["screen", "720p", "1080p", "1440p", "4k"])))),
        Some("fps") => {
            let all = [30u32, 60, 120, 0];
            let n = all[(all.iter().position(|x| *x == p.fps).unwrap_or(3) + 1) % 4];
            update(a, Msg::Set("fps", json!(n)))
        }
        Some("quality") => update(a, Msg::Set("quality", json!(next_of(&p.quality, &["auto", "sharper", "smoother", "low"])))),
        Some("hdr") => update(a, Msg::Set("hdr", json!(!p.hdr))),
        Some("codec") => update(a, Msg::Set("codec", json!(next_of(&p.codec, &["best", "av1", "hevc", "h264"])))),
        Some("lowLatency") => update(a, Msg::Set("lowLatency", json!(!p.low_latency))),
        Some("awayLower") => update(a, Msg::Set("awayLower", json!(!p.away_lower))),
        Some("hotspotAsk") => update(a, Msg::Set("hotspotAsk", json!(!p.hotspot_ask))),
        Some("controller") => update(a, Msg::Set("controller", json!(!p.controller))),
        Some("mouse") => update(a, Msg::Set("mouse", json!(next_of(&p.mouse, &["auto", "desktop", "games"])))),
        Some("sound") => update(a, Msg::Set("sound", json!(next_of(&p.sound, &["device", "stereo", "surround"])))),
        Some("mic") => update(a, Msg::Set("mic", json!(!p.mic))),
        Some("thisOn") => update(a, Msg::ThisPcSet("on", !a.this_pc.on)),
        Some("thisScreen") => update(a, Msg::ThisPcSet("screenOff", !a.this_pc.screen_off)),
        _ => Task::none(),
    }
}

fn on_pad(a: &mut App, b: pad::Button) -> Task<Msg> {
    use pad::Button as P;
    a.ring = true;
    if a.page == Page::Stream {
        return Task::none(); // the stream's own reader has the controller (spad.rs)
    }
    // while its layout is edited the controller is the editor's
    let name = match b {
        P::A => "a",
        P::B => "b",
        P::X => "x",
        P::Y => "y",
        P::Up => "up",
        P::Down => "down",
        P::Left => "left",
        P::Right => "right",
        P::Lb => "lb",
        P::Rb => "rb",
        _ => "",
    };
    if let Some(t) = hearth_ui::arrange::pad(&mut a.describe, name) {
        return t.map(Msg::Describe);
    }
    match b {
        P::A => act(a, 0),
        P::X => act(a, 1),
        P::Y => act(a, 2),
        P::B => back(a),
        P::Up => {
            a.focus = a.focus.saturating_sub(if a.page == Page::Games { cols(a) } else { 1 });
            Task::none()
        }
        P::Down => {
            a.focus += if a.page == Page::Games { cols(a) } else { 1 };
            clamp_focus(a);
            Task::none()
        }
        P::Left => {
            a.focus = a.focus.saturating_sub(1);
            Task::none()
        }
        P::Right => {
            a.focus += 1;
            clamp_focus(a);
            Task::none()
        }
        P::Lb => step_tab(a, -1),
        P::Rb => step_tab(a, 1),
        P::Menu => go(a, Page::Settings),
        P::View => Task::none(),
    }
}

pub fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::None => Task::none(),
        Msg::Describe(dm) => {
            match hearth_ui::studio::act(&dm) {
                Some("pcs") => return update(a, Msg::Go(Page::Pcs)),
                Some("games") => return update(a, Msg::Go(Page::Games)),
                Some("settings") => return update(a, Msg::Go(Page::Settings)),
                Some("play-last") => return update(a, Msg::PlayLast),
                _ => {}
            }
            a.describe.update(dm).map(Msg::Describe)
        }
        Msg::Drag => win::drag(),
        Msg::Max => win::toggle_maximize(),
        Msg::Min => win::minimize(),
        Msg::Close => {
            stream::stop();
            win::close()
        }
        Msg::Resize(d) => win::resize(d),
        Msg::Go(p) => go(a, p),
        Msg::Tab(d) => step_tab(a, d),
        Msg::Focus(i) => {
            a.focus = i;
            Task::none()
        }
        Msg::Booted(st, ts, net, this) => {
            a.ts = ts;
            a.net = net;
            a.this_pc = this;
            match st {
                Ok(s) => {
                    a.me = s.me.clone();
                    a.me_id = s.me_id.clone();
                    a.devices = Load::Ready(link::merge_tailscale(s.devices, &a.ts.peers, &s.me));
                    if a.pick.is_empty() {
                        a.pick = a.picked().map(|d| d.id.clone()).unwrap_or_default();
                    }
                }
                // Hearth Link isn't running here: your Tailscale devices still show (and play, if their Sunshine is on).
                Err(e) if !a.ts.peers.is_empty() => {
                    a.devices = Load::Ready(link::merge_tailscale(Vec::new(), &a.ts.peers, ""));
                    a.note = Some(format!("{e}: showing your Tailscale devices"));
                }
                Err(e) => a.devices = Load::Failed(e),
            }
            let p = a.page;
            let mut t = vec![go(a, p)];
            t.extend(ask_quiet(a));
            // CI's pictures of the stream pages: the stand-in starts by itself.
            if prp::fixture().is_some() && matches!(p, Page::Connecting | Page::Stream | Page::Trouble) {
                if p == Page::Trouble {
                    let d = a.pcs().iter().find(|d| !d.online).map(|d| (*d).clone());
                    if let Some(d) = d {
                        a.pick = d.id.clone();
                        return trouble(a, &d);
                    }
                }
                a.autoplay = true;
                if let Some(id) = a.picked().map(|d| d.id.clone()) {
                    if !a.games.contains_key(&id) {
                        t.push(load_games(a, &id, false));
                    }
                }
            }
            Task::batch(t)
        }
        Msg::Refresh => {
            a.devices = Load::Loading;
            a.remote.clear();
            a.games.clear();
            work(boot, |(s, t, n, p)| Msg::Booted(s, t, n, p))
        }
        Msg::Pick(id) => {
            a.pick = id;
            let p = a.page;
            go(a, p)
        }
        Msg::Remote(id, r) => {
            if let Ok(r) = r {
                // It answered: it's on, whatever its name on Tailscale (the owner, Dec 3: "still showing its sleeping").
                let host = r.host.clone();
                a.remote.insert(id.clone(), r);
                mark_on(a, &id);
                if !host.is_empty() && !a.rtt.contains_key(&id) {
                    return work(move || (id.clone(), ping(&host)), |(i, ms)| Msg::Rtt(i, ms));
                }
            }
            Task::none()
        }
        Msg::Rtt(id, ms) => {
            if let Some(ms) = ms {
                mark_on(a, &id);
                a.rtt.insert(id, ms);
            }
            Task::none()
        }
        Msg::Games(id, r) => {
            let t: Vec<Task<Msg>> = match &r {
                Ok(l) => l.iter().filter_map(|g| g.steam_app().map(|s| s.to_string())).filter(|s| !a.art.contains_key(s)).take(60).map(|s| work(move || (s.clone(), steam_art(s)), |(s, b)| Msg::Art(s, b))).collect(),
                Err(_) => Vec::new(),
            };
            a.games.insert(id, match r { Ok(l) => Load::Ready(l), Err(e) => Load::Failed(e) });
            if a.autoplay {
                a.autoplay = false;
                let what = a.last_played().map(|g| What::Game(g.id.clone())).unwrap_or(What::Desktop);
                return Task::batch([Task::batch(t), play(a, what, false)]);
            }
            Task::batch(t)
        }
        Msg::Art(app, b) => {
            if let Some(b) = b {
                a.art.insert(app, image::Handle::from_bytes(b));
            }
            Task::none()
        }
        Msg::Play(w, full) => play(a, w, full),
        Msg::PlayLast => {
            let w = a.last_played().map(|g| What::Game(g.id.clone())).unwrap_or(What::Desktop);
            play(a, w, false)
        }
        Msg::Wake(id) => {
            a.note = Some("Waking it…".into());
            work(move || (id.clone(), link::wake(&id)), |(i, r)| Msg::Woke(i, r))
        }
        Msg::ToTv(p) => {
            a.note = Some(format!("Asking {} to play {}…", p.tv_name, p.pc_name));
            let truck = a.tvs().iter().any(|d| d.id == p.tv && d.kind == "truck");
            work(move || { let r = link::play_on_tv(&p.tv, &p.tv_name, &p.pc, truck); (p, r) }, |(p, r)| Msg::ToTvSent(p, r))
        }
        Msg::ToTvSent(p, r) => {
            let truck = a.tvs().iter().any(|d| d.id == p.tv && d.kind == "truck");
            a.note = Some(match r {
                Ok(()) if truck => format!("{} is starting {}: play it with touch or a controller on the truck's screen", p.tv_name, p.pc_name),
                Ok(()) => format!("{} is starting {}: pick up the TV's remote or a controller there", p.tv_name, p.pc_name),
                Err(e) => e,
            });
            Task::none()
        }
        Msg::Woke(_, r) => {
            a.note = Some(match r {
                Ok(()) => "Wake sent: it takes about 15 seconds. Check again in a moment.".into(),
                Err(e) => e,
            });
            after(15_000, Msg::Refresh)
        }
        Msg::Cancel | Msg::End => {
            stream::stop();
            a.page = Page::Pcs;
            a.menu = false;
            a.frame = None;
            a.video = None;
            if a.full && !a.ally {
                return set_full(a, false);
            }
            Task::none()
        }
        Msg::Tick => Task::none(),
        Msg::Dd(d) => {
            a.dd = if a.dd == d { None } else { d };
            if let Some(k) = a.dd {
                a.motion.restart(&format!("dd:{k}"), 0.0, 1.0, hearth_ui::motion::QUICK);
            }
            Task::none()
        }
        Msg::Frame(now) => {
            a.motion.tick(now);
            Task::none()
        }
        Msg::Set(k, v) => {
            a.dd = None;
            if let Err(e) = prefs::set(&a.prefs, k, v) {
                a.note = Some(e);
            }
            a.prefs = prefs::load();
            Task::none()
        }
        Msg::Quality(q) => {
            let _ = update(a, Msg::Set("quality", json!(q)));
            // The PC takes a new picture quality by starting the picture again (the game keeps running).
            if a.page == Page::Stream {
                if let Some(mut ask) = a.ask.clone() {
                    ask.want = a.want(!ask.lan, false);
                    ask.wake = false;
                    a.ask = Some(ask.clone());
                    stream::start(ask);
                }
            }
            Task::none()
        }
        Msg::Chip(c) => {
            a.chip = c;
            a.focus = 0;
            Task::none()
        }
        Msg::Sort => {
            a.sort = if a.sort == "last" { "name".into() } else { "last".into() };
            Task::none()
        }
        Msg::Search(s) => {
            a.search = s;
            a.focus = 0;
            Task::none()
        }
        Msg::SearchToggle => {
            a.searching = !a.searching;
            if a.searching {
                return iced::widget::operation::focus(SEARCH_ID);
            }
            Task::none()
        }
        Msg::Keyboard => {
            hearth_ui::run::open_keyboard();
            Task::none()
        }
        Msg::MousePlace(p) => {
            if let Some(p) = p {
                prp::grab::start(p);
            }
            Task::none()
        }
        Msg::MouseToggle => {
            a.mouse_on = !a.mouse_on;
            Task::none()
        }
        Msg::MicToggle => {
            let on = !a.prefs.mic;
            let _ = update(a, Msg::Set("mic", json!(on)));
            if a.page == Page::Stream {
                if let Some(mut ask) = a.ask.clone() {
                    ask.want.mic = on;
                    ask.wake = false;
                    a.ask = Some(ask.clone());
                    stream::start(ask);
                }
            }
            Task::none()
        }
        Msg::StatsToggle => {
            a.stats_on = !a.stats_on;
            Task::none()
        }
        Msg::TouchToggle => {
            a.touch_mouse = !a.touch_mouse;
            Task::none()
        }
        Msg::Menu => {
            if a.ally {
                a.menu = !a.menu;
                a.menu_focus = 0;
                stream::set_menu_open(a.menu);
                Task::none()
            } else if a.bar_asked {
                a.bar_asked = false;
                a.bar = false;
                Task::none()
            } else {
                ask_bar(a)
            }
        }
        Msg::FullScreen => {
            let on = !a.full;
            set_full(a, on)
        }
        Msg::BarHide(g) => {
            if g == a.bar_gen {
                a.bar_asked = false;
                if !a.stats_on {
                    a.bar = false;
                }
            }
            Task::none()
        }
        Msg::CheckAgain => {
            a.trouble = None;
            a.note = None;
            let id = a.pick.clone();
            Task::batch([update(a, Msg::Refresh), work(move || (id.clone(), link::remote(&id)), |(i, r)| Msg::Remote(i, r))])
        }
        Msg::OpenStore => {
            let opened = std::process::Command::new("hearth-store-app").args(["--page", "updates"]).spawn().map(|mut c| { std::thread::spawn(move || c.wait()); });
            if opened.is_err() {
                a.note = Some("Hearth Store couldn't open. Open it from the app menu, then Updates.".into());
            }
            Task::none()
        }
        Msg::SendLogs => {
            let note = format!("PC Remote Play: couldn't reach {}", a.trouble.as_ref().map(|t| t.0.clone()).unwrap_or_default());
            Task::perform(hearth_ui::run::spawn(vec!["hearth-send-logs".into(), note]), |o| Msg::Sent(o.ok))
        }
        Msg::Sent(ok) => {
            a.note = Some(if ok { "Logs sent".into() } else { "Couldn't send the logs".into() });
            Task::none()
        }
        Msg::Message => {
            let Some((name, _, id)) = a.trouble.clone() else { return Task::none() };
            let me = if a.me.is_empty() { "Someone".to_string() } else { a.me.clone() };
            let text = format!("{me} wants to play on {name}: could you wake it (press a key)?");
            work(move || link::note(&id, &text), |r| Msg::Sent(r.is_ok()))
        }
        Msg::ThisPcSet(k, on) => {
            let h = remote_helper();
            let v = if on { "on" } else { "off" };
            Task::perform(hearth_ui::run::spawn(vec!["python3".into(), h, "set".into(), k.into(), v.into()]), |_| Msg::None)
                .chain(work(read_this_pc, Msg::ThisPcGot))
        }
        Msg::ThisPcGot(t) => {
            a.this_pc = t;
            Task::none()
        }
        Msg::Size(w, h) => {
            a.size = (w, h);
            Task::none()
        }
        Msg::Allocated(h, alloc) => {
            a.allocating = false;
            let ok = alloc.0.lock().map(|g| g.is_some()).unwrap_or(false);
            if ok && a.page == Page::Stream {
                a.frame = Some(h);
                a.shown = Some(alloc);
                if let Some(m) = a.pending_made.take() {
                    stream::shown(m);
                }
            }
            match a.next_frame.take() {
                Some(h) if stream::running() => {
                    a.pending_made = a.next_made.take();
                    show_frame(a, h)
                }
                _ => Task::none(),
            }
        }
        Msg::Ev((g, e)) => {
            if g != stream::current() {
                return Task::none();
            }
            on_stream(a, e)
        }
        Msg::Input(e) => forward(a, e),
        Msg::Key(ev) => on_key(a, ev),
        Msg::Pad(b) => on_pad(a, b),
    }
}

// ------------------------------------------------------------------ the window
fn view(a: &App) -> iced::Element<'_, Msg> {
    if a.ally {
        ally::view(a)
    } else {
        desk::view(a)
    }
}

fn sized(e: iced::Event, _s: iced::event::Status, _w: window::Id) -> Option<Msg> {
    match e {
        iced::Event::Window(window::Event::Opened { size, .. }) | iced::Event::Window(window::Event::Resized(size)) => Some(Msg::Size(size.width, size.height)),
        _ => None,
    }
}

fn inputs(e: iced::Event, _s: iced::event::Status, _w: window::Id) -> Option<Msg> {
    match e {
        iced::Event::Mouse(_) | iced::Event::Touch(_) => Some(Msg::Input(e)),
        _ => None,
    }
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut s = vec![iced::keyboard::listen().map(Msg::Key), Subscription::run(pad::presses).map(Msg::Pad), Subscription::run(stream::events).map(Msg::Ev), iced::event::listen_with(sized)];
    if a.page == Page::Connecting {
        s.push(iced::time::every(Duration::from_secs(1)).map(|_| Msg::Tick));
    }
    if a.page == Page::Stream {
        s.push(iced::event::listen_with(inputs));
    }
    s.push(a.motion.subscription(Msg::Frame));
    Subscription::batch(s)
}

fn theme(_a: &App) -> iced::Theme {
    iced::Theme::custom("Hearth PC Remote Play", iced::theme::Palette { background: look::BG, text: look::TX, primary: look::ACC, success: look::OK, warning: look::WARN, danger: look::BAD })
}

fn main() -> iced::Result {
    if app::flag("--version") {
        println!("Hearth PC Remote Play {}, a Hearth Store app (GPL-3.0-or-later).", env!("CARGO_PKG_VERSION"));
        println!("Its streaming core is Moonlight's (moonlight-common-c, through moonlight-common-rust; GPL-3.0).");
        return Ok(());
    }
    if app::handle_cli(
        "hearth-pc-remote-play",
        "Hearth PC Remote Play: play your own PCs from anywhere (a Hearth Store app).\n  --page pcs|games|connecting|stream|settings|trouble\n  --game-mode             the Ally's Game Mode pages (also when started in gamescope)\n  --show menu,stats       (pictures)",
    ) {
        return Ok(());
    }
    let _ = prp::input::HOLD_MS;
    let ally = game_mode();
    // Frames are shown the moment they're drawn, not held for the screen's next refresh in a queue (iced's own
    // setting; on Wayland the desktop still shows whole frames, so nothing tears). An ICED_PRESENT_MODE already set
    // wins.
    if std::env::var_os("ICED_PRESENT_MODE").is_none() {
        std::env::set_var("ICED_PRESENT_MODE", "no_vsync");
    }
    let mut w = app::window("hearth-pc-remote-play", (1600.0, 900.0), (1100.0, 680.0));
    if ally {
        w.fullscreen = true;
    }
    iced::application(App::new, update_and_mouse, view)
        .title("Hearth PC Remote Play")
        .subscription(subscription)
        .theme(theme)
        .window(w)
        .default_font(app::INTER)
        .run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn auto_follows_what_the_pc_is_doing() {
        // The owner, Dec 24: "the auto switch on the mouse dosnt work for desktop and game" (it was always the desktop's).
        use super::games_mouse as g;
        assert!(!g("auto", None, true), "the desktop: moves as on the PC");
        assert!(g("auto", None, false), "a game was started, and the PC can't tell");
        assert!(g("auto", Some(true), true), "a game opened from the desktop took the mouse");
        assert!(!g("auto", Some(false), false), "the game's menu shows the pointer");
        assert!(g("games", Some(false), true) && !g("desktop", Some(true), false), "his own choice always wins");
        let src = include_str!("main.rs");
        assert!(src.contains("prp::grab::hold(on && games_now(a));") && src.contains("a.mouse_on && !a.menu && !a.bar_asked"));
    }

    #[test]
    fn this_devices_pointer_hides_over_the_picture_while_the_mouse_plays() {
        // The owner, Dec 11: two pointers (the laptop's and the PC's in the picture).
        assert!(crate::desk::hide_pointer(true));
        assert!(!crate::desk::hide_pointer(false));
        let src = include_str!("desk.rs");
        // and comes back while the guide (or the bar he asked for) is open (the owner, Dec 24)
        assert!(src.contains("vec![over_picture(picture, a.mouse_on && !a.menu && !a.bar_asked)]"));
        assert!(include_str!("ally.rs").contains("crate::desk::over_picture(picture, a.mouse_on && !a.menu && !a.bar_asked)"));
    }

    #[test]
    fn a_failed_picture_says_couldnt_play_and_names_the_step() {
        // The owner, Dec 11: "Can't reach chris-hearth" over four green ticks, when it was the picture that failed.
        let why = "The screen's pixels are in a form Hearth Stream doesn't read yet (0x34324742)";
        let c = super::played_check(4, Some(why)).unwrap();
        assert_eq!((c.title.as_str(), c.state), ("The picture", 1));
        assert_eq!(c.line, why);
        assert_eq!(super::trouble_title(4, "chris-hearth"), "Couldn't play on chris-hearth");
        assert_eq!(super::trouble_title(1, "chris-hearth"), "Can't reach chris-hearth");
        assert!(super::played_check(1, Some("x")).is_none());
        assert!(super::played_check(4, None).is_none());
    }

    #[test]
    fn the_hearth_link_step_that_failed_is_on_the_list_and_never_all_green_with_one_needs_you() {
        // The owner, Dec 5: four green ticks under "One needs you; the rest are fine", the real reason only in a note.
        let ok = |t: &str| super::Check { title: t.into(), line: "fine".into(), state: 0 };
        let mut l = vec![ok("Tailscale on here"), ok("chris-hearth is on Tailscale"), ok("It's awake"), ok("Let my devices play on this PC")];
        assert!(!super::trouble_line(&l).contains("One needs you"), "all green: no step is said to need you");
        let note = "chris-hearth isn't paired in Hearth Link yet. On chris-hearth, update Hearth Store (Updates) and open it once: Hearth Link restarts with its update and pairs your Tailscale devices by itself. Then Try again.";
        let c = super::link_check(Some(note), "chris-hearth").expect("the Hearth Link step is listed");
        assert_eq!((c.state, c.title.as_str()), (1, "chris-hearth is paired in Hearth Link"));
        assert!(c.line.contains("update Hearth Store"), "its fix button is Open Hearth Store");
        l.push(c);
        assert!(super::trouble_line(&l).contains("One needs you"));
        let old = super::link_check(Some(prp::link::OLD_LINK), "chris-hearth").unwrap();
        assert_eq!(old.state, 1);
        assert!(super::link_check(Some("Logs sent"), "chris-hearth").is_none());
        assert!(super::link_check(None, "chris-hearth").is_none());
    }

    #[test]
    fn a_hearth_link_pc_is_never_told_to_turn_on_tailscale() {
        // The owner, Dec 5, 2026: Remote play rides on Hearth Link; Tailscale off must not count as something wrong.
        let d = |id: &str| prp::link::Device { id: id.into(), name: "chris-hearth".into(), online: true, lan: false, relation: "mine".into(), kind: "pc".into(), can_wake: true, last_seen: 5 };
        let l = super::reach_checks(true, false, "", &d("nv"), 10);
        assert_eq!(l.iter().map(|c| (c.title.as_str(), c.state)).collect::<Vec<_>>(), vec![("Hearth Link on here", 0), ("chris-hearth is paired with this device", 0)]);
        assert!(!super::trouble_line(&l).contains("need"), "Tailscale being off needs nothing from you");
        // Hearth Link not running here is what needs you.
        assert_eq!(super::reach_checks(false, true, "chris@", &d("nv"), 10)[0].state, 1);
        // A PC that's only on your Tailscale still goes over Tailscale, so that's what's checked for it.
        let t = super::reach_checks(true, false, "", &d("ts:chris-ally.tail1.ts.net"), 10);
        assert_eq!((t[0].title.as_str(), t[0].state), ("Tailscale on here", 1));
        assert_eq!(t[1].title, "chris-hearth is on Tailscale");
    }

    #[test]
    fn the_truck_is_listed_with_your_tvs_never_as_a_pc() {
        use super::{screens_of, screens_title, Device};
        let dev = |id: &str, name: &str, kind: &str, rel: &str, online: bool| Device { id: id.into(), name: name.into(), online, lan: true, relation: rel.into(), kind: kind.into(), can_wake: false, last_seen: 1 };
        let v = vec![
            dev("pc1", "Nvidia PC", "desktop", "mine", true),
            dev("tr1", "Truck", "truck", "mine", true),
            dev("tv1", "Living room TV", "tv", "mine", true),
            dev("tv2", "Bedroom TV", "tv", "mine", false),
            dev("tr2", "Dad's truck", "truck", "family", true),
            dev("ts:tr", "truck", "truck", "mine", true),
        ];
        let l: Vec<&str> = screens_of(&v).iter().map(|d| d.id.as_str()).collect();
        assert_eq!(l, ["tv1", "tr1", "tv2"], "on first, TVs before the truck; a family member's or Tailscale-only one isn't yours to send to");
        assert_eq!(screens_title(&["tv"]), "Your TV");
        assert_eq!(screens_title(&["truck"]), "Your truck");
        assert_eq!(screens_title(&["tv", "truck"]), "Your TV and truck");
        // My PCs never offers to play the truck (or a TV) itself.
        let pcs: Vec<&str> = super::pcs_of(&v).iter().map(|d| d.id.as_str()).collect();
        assert_eq!(pcs, ["pc1"]);
    }

    #[test]
    fn your_tv_plays_the_picked_pc_and_this_one_only_when_each_can() {
        use super::{tv_plays_of, Device};
        let dev = |id: &str, name: &str, kind: &str, rel: &str, online: bool| Device { id: id.into(), name: name.into(), online, lan: true, relation: rel.into(), kind: kind.into(), can_wake: false, last_seen: 1 };
        let tv = dev("tv1", "Living room TV", "tv", "mine", true);
        let off_tv = dev("tv2", "Bedroom TV", "tv", "mine", false);
        let pc = dev("pc1", "Nvidia PC", "pc", "mine", true);
        let l = tv_plays_of(&[&tv, &off_tv], Some(&pc), "me0", "Laptop", true);
        assert_eq!(l.iter().map(|p| (p.tv.as_str(), p.pc.as_str())).collect::<Vec<_>>(), [("tv1", "pc1"), ("tv1", "me0")], "a TV that's off gets no button");
        assert_eq!(l[1].pc_name, "Laptop");
        // This device doesn't let your devices play on it: no button for it.
        assert_eq!(tv_plays_of(&[&tv], Some(&pc), "me0", "Laptop", false).len(), 1);
        // A family member's PC, one that's off or a Tailscale-only one isn't sent to your TV.
        for p in [dev("pc2", "Dad's PC", "pc", "family", true), dev("pc3", "Off PC", "pc", "mine", false), dev("ts:x", "x", "pc", "mine", true)] {
            assert!(tv_plays_of(&[&tv], Some(&p), "", "", false).is_empty(), "{}", p.name);
        }
    }

    #[test]
    fn a_big_answer_is_read_whole() {
        // tailscale status --json bigger than a pipe holds (64 KB) came back empty: every PC looked asleep.
        let s = super::output(&["sh", "-c", "yes x | head -c 300000"], 5);
        assert_eq!(s.len(), 300000);
    }

    #[test]
    fn tailscale_ping_in_ms() {
        assert_eq!(super::parse_ping("pong from chris-hearth (100.64.1.2) via 203.0.113.9:41641 in 18ms\n"), Some(18));
        assert_eq!(super::parse_ping("pong from pc (100.64.1.2) via DERP(dfw) in 42.6ms"), Some(43));
        assert_eq!(super::parse_ping("timeout waiting for ping reply"), None);
        assert_eq!(super::parse_plain_ping("64 bytes from 10.77.0.1: icmp_seq=1 ttl=64 time=18.4 ms\n"), Some(18));
        assert_eq!(super::parse_plain_ping("1 packets transmitted, 0 received, 100% packet loss"), None);
        assert!(super::on_hearth_network("chris-hearth.hearth") && super::on_hearth_network("10.77.3.4"));
        assert!(!super::on_hearth_network("chris-hearth.tail0e2082.ts.net") && !super::on_hearth_network("10.7.1.1"));
    }
}
