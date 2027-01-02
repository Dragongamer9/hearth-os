//! The helper's own window: what you get from Open in the Hearth Store or the app menu (`hearth-helper` with nothing
//! after it). A first window, ahead of the approved boards' own pages (docs/mockups/hearth-helper; none of their
//! checklist is ticked by this): may the helper change this PC, are Claude, ChatGPT and Grok Build connected, and What the helper changed with
//! Undo. Everything shown is read from the files now, and again whenever one of them changes (red flag 18); opening it writes
//! nothing; only what you press is saved.

use hearth_helper::{ai_setup, claude_setup, journal, tools};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag, E};
use hearth_ui::app::{self, win};
use hearth_ui::ui::TitleMsgs;
use iced::widget::{column, row, scrollable, Column, Row};
use iced::{Element, Length, Subscription, Task};

pub const APP: &str = "helper";

use hearth_ui::blocks::{bl, PageDef};
use hearth_ui::studio::{tile, Kit};
use hearth_ui::ui::G;
/// Edit layout: the window's cards (each a part, in the order they're read).
const BLOCKS: &[PageDef] = &[PageDef {
    id: "window",
    title: "Hearth Helper",
    blocks: &[
        bl("allow", "Let the helper change this PC", 0, 0, 12, 3),
        bl("claude", "Claude", 0, 3, 6, 3),
        bl("others", "ChatGPT and Grok Build", 6, 3, 6, 3),
        bl("changes", "What the helper changed", 0, 6, 12, 4),
        bl("never", "What it never does", 0, 10, 12, 2),
    ],
}];
const KIT: Kit = Kit { name: "Helper", buttons: &[tile("refresh", "Look again", G::Sync)], panes: &[], info: &[tile("may", "May change this PC", G::Shield)], pane_page: "window", bars: &[], menus: &[] };

#[derive(Debug, Clone)]
pub enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Theme,
    Refresh,
    Allow(bool),
    AdminQuiet(bool),
    Claude(bool),
    /// ChatGPT or Grok Build (ai_setup's id): connect (or put right) or disconnect
    Ai(&'static str, bool),
    Undo(String),
    /// Its settings in a window of their own (Settings, `--page hearth-helper`)
    Settings,
    Drag,
    Max,
    Min,
    WClose,
    Resize(iced::window::Direction),
}

/// One of Claude's apps as it stands now.
pub struct ClaudeApp {
    pub name: String,
    pub installed: bool,
    pub connected: bool,
    pub state: String,
}

/// ChatGPT or Grok Build as it stands now, read from its own settings file by what it means (ai_setup).
pub struct OtherAi {
    pub id: &'static str,
    pub app: &'static str,
    pub installed: bool,
    pub connected: bool,
    /// Hearth may write its file (it can be read, and Hearth's entry is where Hearth puts it).
    pub writable: bool,
    /// Connected, but something to put right (the wrong AI's name, too short a wait).
    pub fix: Option<String>,
    pub words: String,
}

pub struct App {
    pub describe: hearth_ui::describe::Describe,
    pub p: hearth_ui::Pal,
    pub allowed: bool,
    /// Admin commands with no window on the PC: as the two root files stand now.
    pub admin_quiet: bool,
    pub claude: Vec<ClaudeApp>,
    pub others: Vec<OtherAi>,
    /// None: the list couldn't be read (said, never shown as empty).
    pub changes: Option<Vec<journal::Change>>,
    pub said: String,
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Everything the window shows, read now.
fn read(a: &mut App) {
    a.allowed = tools::gate::changes_allowed();
    a.admin_quiet = tools::command::without_asking();
    a.claude = claude_setup::places()
        .iter()
        .map(|p| {
            let s = claude_setup::standing(p);
            ClaudeApp { name: capital(p.name), installed: p.installed, connected: s == claude_setup::Standing::Connected, state: capital(claude_setup::words(&s)) }
        })
        .collect();
    a.others = ai_setup::ALL
        .iter()
        .map(|ai| {
            let l = ai_setup::look(ai);
            OtherAi {
                id: ai.id,
                app: ai.app,
                installed: l.state != "not on this PC",
                connected: l.connected(),
                writable: l.state != "unreadable" && !l.by_hand,
                fix: l.fix.clone(),
                words: ai_setup::words(ai, &l),
            }
        })
        .collect();
    a.changes = match journal::list(&journal::file()) {
        journal::Listed::Changes(v) => Some(v),
        journal::Listed::Unreadable => None,
    };
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let mut a = App { describe: hearth_ui::describe::Describe::new(APP, "Hearth Helper").with_pages(BLOCKS).with_kit(&KIT), p: hearth_ui::theme::load(), allowed: false, admin_quiet: false, claude: Vec::new(), others: Vec::new(), changes: Some(Vec::new()), said: String::new() };
        read(&mut a);
        (a, Task::none())
    }
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => {
            if hearth_ui::studio::act(&dm) == Some("refresh") {
                return update(a, Msg::Refresh);
            }
            return a.describe.update(dm).map(Msg::Describe);
        }
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Refresh => read(a),
        Msg::Allow(on) => {
            a.said = match tools::gate::allow_changes(on) {
                Ok(()) if on => "The helper may change this PC now. Every change is written down below, before it's made.".into(),
                Ok(()) => "The helper can only look now. Nothing it already changed was touched.".into(),
                Err(e) => format!("Couldn't save that: {e}"),
            };
            read(a);
        }
        Msg::AdminQuiet(on) => {
            a.said = match tools::command::set_without_asking(on) {
                Ok(_) if on => "Admin work no longer opens a window on this PC. The AI's own app is where you're asked.".into(),
                Ok(_) => "Admin work asks on this PC again.".into(),
                Err(e) => e,
            };
            read(a);
        }
        Msg::Claude(on) => {
            let r = claude_setup::set(on);
            a.said = r["next"].as_str().unwrap_or("").to_string();
            read(a);
        }
        Msg::Ai(id, on) => {
            if let Some(ai) = ai_setup::ALL.iter().find(|x| x.id == id) {
                let r = ai_setup::set(ai, on);
                a.said = r["next"].as_str().unwrap_or("").to_string();
            }
            read(a);
        }
        Msg::Settings => hearth_ui::run::detached(&["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-settings-app --page hearth-helper"]),
        Msg::Undo(id) => {
            a.said = match tools::undo(&id) {
                Ok(v) => format!("Taken back: {}", v["taken_back"].as_str().unwrap_or("that change")),
                Err(e) => format!("Couldn't take that back: {e}"),
            };
            read(a);
        }
        Msg::Drag => return win::drag(),
        Msg::Max => return win::toggle_maximize(),
        Msg::Min => return win::minimize(),
        Msg::WClose => return win::close(),
        Msg::Resize(d) => return win::resize(d),
    }
    Task::none()
}

fn allow_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let words = if a.allowed {
        "On: an AI you've connected can do on this PC what you can: change settings and files, open apps, click and type, run commands. Each change is written down below before it's made."
    } else {
        "Off: an AI you've connected can look (this PC, your games, files, the screen, Hearth's log) but can't change anything."
    };
    let left: Column<'_, Msg> = column![k::h2(&p, "Let the helper change this PC"), k::mu(&p, words, 12.0)].spacing(4.0).width(Length::Fill);
    let r: Row<'_, Msg> = row![left, k::switch(&p, a.allowed, Some(Msg::Allow(!a.allowed)))].spacing(14.0).align_y(iced::Center);
    let quiet_words = if a.admin_quiet {
        "On: admin commands run with no window on this PC; the AI's own app is where you're asked. With this on, anything running as you can run commands as admin through the helper's program, not only an AI."
    } else {
        "Off: an admin command opens Hearth's password window on this PC. Turning this on asks here once; after that you're only asked in the AI's own app. It also means anything running as you could run commands as admin, not only an AI."
    };
    let left2: Column<'_, Msg> = column![k::h2(&p, "Admin work without asking on this PC"), k::mu(&p, quiet_words, 12.0)].spacing(4.0).width(Length::Fill);
    let r2: Row<'_, Msg> = row![left2, k::switch(&p, a.admin_quiet, Some(Msg::AdminQuiet(!a.admin_quiet)))].spacing(14.0).align_y(iced::Center);
    k::card_fit(&p, column![r, k::line(&p), r2].spacing(12.0))
}

fn claude_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c: Column<'_, Msg> = Column::new().spacing(8.0);
    c = c.push(k::h2(&p, "Claude"));
    c = c.push(k::mu(&p, "Through the Claude app or Claude Code on this PC, with the plan you already have. Hearth adds its tools to Claude's own settings; Claude still asks you before each one.", 12.0));
    for x in &a.claude {
        let tag: E<'_, Msg> = if x.connected {
            k::tag(&p, "Connected", Tag::Ok)
        } else if x.installed {
            k::tag(&p, "Not connected", Tag::Warn)
        } else {
            k::tag(&p, "Not on this PC", Tag::Dk)
        };
        let line: Row<'_, Msg> = row![k::tx(&p, x.name.clone(), 13.0), tag, k::mu1(&p, if x.connected || !x.installed { String::new() } else { x.state.clone() }, 11.0), k::fill()].spacing(8.0).align_y(iced::Center);
        c = c.push(line);
    }
    let installed = a.claude.iter().any(|x| x.installed);
    let to_connect = a.claude.iter().any(|x| x.installed && !x.connected);
    let connected = a.claude.iter().any(|x| x.connected);
    let mut buttons: Row<'_, Msg> = Row::new().spacing(8.0).align_y(iced::Center);
    buttons = buttons.push(k::chip(&p, "Connect Claude", if to_connect { Ch::Acc } else { Ch::Plain }, Sz::Md, if to_connect { Some(Msg::Claude(true)) } else { None }));
    buttons = buttons.push(k::chip(&p, "Disconnect", Ch::Plain, Sz::Md, if connected { Some(Msg::Claude(false)) } else { None }));
    let why = if !installed {
        "Neither is on this PC yet. Install the Claude app or Claude Code, open it once, then come back."
    } else if !to_connect {
        "Connected. If Claude was open, close and reopen it so it sees Hearth's tools."
    } else {
        ""
    };
    buttons = buttons.push(k::mu(&p, why, 11.0));
    c = c.push(buttons);
    k::card_fit(&p, c)
}

/// ChatGPT (the ChatGPT app and Codex) and Grok Build: the same tools, the same asking first, the same list of changes
/// as Claude (the owner, Dec 18, 2026: "ANYthing that you can do with the helper GPT can do it as well").
fn others_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c: Column<'_, Msg> = Column::new().spacing(8.0);
    c = c.push(k::h2(&p, "ChatGPT and Grok Build"));
    c = c.push(k::mu(&p, "Through the ChatGPT app or Codex, or Grok Build, on this PC, with the plan you already have. They get every tool Claude gets, ask you the same way, and what they change is written down below with their own name.", 12.0));
    for x in &a.others {
        let tag: E<'_, Msg> = if x.connected && x.fix.is_some() {
            k::tag(&p, "Connected, needs a fix", Tag::Warn)
        } else if x.connected {
            k::tag(&p, "Connected", Tag::Ok)
        } else if x.installed {
            k::tag(&p, "Not connected", Tag::Warn)
        } else {
            k::tag(&p, "Not on this PC", Tag::Dk)
        };
        let line: Row<'_, Msg> = row![k::tx(&p, x.app, 13.0), tag, k::fill()].spacing(8.0).align_y(iced::Center);
        c = c.push(line);
        let can = x.installed && x.writable;
        let (label, go, accent) = if x.connected && x.fix.is_some() {
            ("Put it right", Msg::Ai(x.id, true), true)
        } else if x.connected {
            ("Connected", Msg::Ai(x.id, true), false)
        } else {
            ("Connect", Msg::Ai(x.id, true), true)
        };
        let first = if x.connected && x.fix.is_none() { None } else { can.then_some(go) };
        let label = if label == "Connect" { format!("Connect {}", x.app) } else { label.to_string() };
        let mut buttons: Row<'_, Msg> = Row::new().spacing(8.0).align_y(iced::Center);
        buttons = buttons.push(k::chip(&p, label, if accent && first.is_some() { Ch::Acc } else { Ch::Plain }, Sz::Md, first));
        buttons = buttons.push(k::chip(&p, "Disconnect", Ch::Plain, Sz::Md, (x.connected && x.writable).then_some(Msg::Ai(x.id, false))));
        let why = if !x.installed {
            format!("Install {} and open it once, then come back.", x.app)
        } else if x.connected && x.fix.is_none() {
            format!("Connected. If {} was open, close and reopen it so it sees Hearth's tools.", x.app)
        } else {
            x.words.clone()
        };
        buttons = buttons.push(k::mu(&p, why, 11.0));
        c = c.push(buttons);
    }
    k::card_fit(&p, c)
}

fn changes_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c: Column<'_, Msg> = Column::new().spacing(8.0);
    c = c.push(k::h2(&p, "What the helper changed"));
    match &a.changes {
        None => {
            c = c.push(k::para(k::RED, "This list couldn't be read, so Hearth isn't guessing what's in it. Nothing in it was changed.", 12.0));
            c = c.push(row![k::chip(&p, "Try again", Ch::Plain, Sz::Md, Some(Msg::Refresh)), k::fill()]);
        }
        Some(v) if v.is_empty() => {
            c = c.push(k::mu(&p, "Nothing yet. When the helper changes something it shows here first, with what was there before and an Undo.", 12.0));
        }
        Some(v) => {
            let mut day = String::new();
            for ch in v.iter().take(200) {
                let d = hearth_ui::time::day(ch.at);
                if d != day {
                    c = c.push(k::cap(&p, d.clone()));
                    day = d;
                }
                let (tag, undo): (E<'_, Msg>, E<'_, Msg>) = if ch.undone_at != 0 {
                    (k::tag(&p, "Taken back", Tag::Dk), k::gap(1.0, 1.0))
                } else if ch.can_undo() {
                    (k::tag(&p, "Can be undone", Tag::Ok), k::chip(&p, "Undo", Ch::Plain, Sz::Sm, Some(Msg::Undo(ch.id.clone()))))
                } else {
                    (k::tag(&p, "Nothing to undo", Tag::Dk), k::gap(1.0, 1.0))
                };
                let mut under = format!("{} · {}", hearth_ui::time::clock(ch.at), ch.ai);
                if !ch.asked.is_empty() {
                    under.push_str(&format!(" · you asked: \u{201c}{}\u{201d}", ch.asked));
                }
                if let journal::Undo::Nothing { why } = &ch.undo {
                    under.push_str(&format!(" · {}", capital(why)));
                }
                let left: Column<'_, Msg> = column![k::para(p.text, ch.what.clone(), 13.0), k::mu(&p, under, 11.0)].spacing(3.0).width(Length::Fill);
                let line: Row<'_, Msg> = row![left, tag, undo].spacing(10.0).align_y(iced::Center);
                c = c.push(line);
                c = c.push(k::line(&p));
            }
            if v.len() > 200 {
                c = c.push(k::mu(&p, format!("And {} older ones.", v.len() - 200), 11.0));
            }
        }
    }
    k::card_fit(&p, c)
}

fn never_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c: Column<'_, Msg> = Column::new().spacing(5.0);
    c = c.push(k::h2(&p, "What the helper asks you first, and what it never does"));
    for s in [
        "Anything that changes how this PC starts (the boot menu, the kernel, the system image) or a disk's partitions, or would delete your whole home folder: the AI has to show you exactly what in its chat first, and it runs only after your yes.",
        "Admin changes: Hearth's own password window asks you on this PC, unless you turned on Admin work without asking above. The AI never sees a password, and can't click or type while you're being asked.",
        "Restart, shut down, sign out and sleep: written down below first, with five seconds' notice.",
        "It never reads or writes where passwords, keys and sign-ins are kept.",
        "It never changes anything while the switch above is off.",
    ] {
        c = c.push(k::mu(&p, format!("\u{2022}  {s}"), 12.0));
    }
    k::card_fit(&p, c)
}

/// What it shows, with what's pressed in it told to the one log.
fn told(a: &App) -> Element<'_, Msg> {
    hearth_ui::said::watch(view(a))
}

fn view(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    a.describe.values(vec![("may", if a.allowed { "On" } else { "Off" }.to_string())]);
    let items: Vec<(&'static str, Element<'_, Msg>)> = vec![("allow", allow_card(a)), ("claude", claude_card(a)), ("others", others_card(a)), ("changes", changes_card(a)), ("never", never_card(a))];
    let page = hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "window",
        items,
        move |ps| {
            let mut c: Column<'_, Msg> = Column::new().spacing(12.0).padding(k::pad(18.0, 24.0, 18.0, 24.0));
            c = c.push(k::h1(&p, "Hearth Helper"));
            c = c.push(k::mu(&p, "Ask an AI why something isn't working, and let it fix it. Everything it changes is written down here, and most of it can be undone.", 12.0));
            for id in ["allow", "claude", "others", "changes", "never"] {
                c = c.push(ps.take(id));
            }
            scrollable(c).height(Length::Fill).into()
        },
        Msg::Describe,
    );
    let mut body: Column<'_, Msg> = Column::new();
    body = body.push(iced::widget::container(page).width(Length::Fill).height(Length::Fill));
    if !a.said.is_empty() {
        body = body.push(iced::widget::container(k::said(&p, &a.said)).padding(k::pad(0.0, 24.0, 10.0, 24.0)));
    }
    let bar = k::Bar {
        letters: "H",
        from: k::rgb("#ffa861"),
        to: k::rgb("#d9541e"),
        title: "Hearth Helper",
        line: String::new(),
        middle: None,
        right: vec![k::chip(&p, "Settings", Ch::Plain, Sz::Sm, Some(Msg::Settings)), k::edit_layout(&p, Msg::Describe(hearth_ui::arrange::edit_layout()))],
        msgs: TitleMsgs { drag: Msg::Drag, maximize: Msg::Max, minimize: Some(Msg::Min), close: Msg::WClose },
        open: Msg::Describe(hearth_ui::describe::DMsg::Open),
    };
    k::window(&p, &a.describe, bar, body.into(), ("Hearth Helper", "A first window: more of it is on the way"), Msg::Resize, Msg::Describe)
}

fn subscription(_a: &App) -> Subscription<Msg> {
    Subscription::batch([
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        // an AI may change something while this is open: read again when one of the files changes
        Subscription::run(watch).map(|_| Msg::Refresh),
    ])
}

/// When each file the window shows was last written (and its size).
fn stamp() -> Vec<Option<(std::time::SystemTime, u64)>> {
    let mut files = vec![journal::file(), tools::gate::file()];
    files.extend(claude_setup::places().into_iter().map(|p| p.file));
    files.extend(ai_setup::ALL.iter().map(|ai| ai_setup::file(ai)));
    files.iter().map(|f| std::fs::metadata(f).ok().and_then(|m| Some((m.modified().ok()?, m.len())))).collect()
}

/// Yields () when one of those files changed. One thread that looks every 2 seconds and says nothing while nothing
/// changes, so the window draws only when there's something new (red flag 19).
fn watch() -> futures::channel::mpsc::UnboundedReceiver<()> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = std::thread::Builder::new().name("hearth-helper-watch".into()).stack_size(64 * 1024).spawn(move || {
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

pub fn run() -> iced::Result {
    let w = app::window("hearth-helper", (900.0, 760.0), (640.0, 480.0));
    iced::application(App::new, update, told).title(|_: &App| hearth_ui::words::shown("Hearth Helper".to_string().into()).into_owned()).subscription(subscription).theme(|a: &App| app::iced_theme(&a.p)).window(w).default_font(app::INTER).run()
}

#[test]
fn helper_card_stays_solid_when_glass_is_off() {
    let mut p = hearth_ui::theme::load();
    p.bg.a = 1.0;
    p.panel.a = 1.0;
    let style = k::card_style(&p)(&iced::Theme::Dark);
    assert_eq!(style.background, Some(iced::Background::Color(p.panel)));
    assert_eq!(style.border.width, 1.0);
    assert_eq!(style.border.color, p.line);
}
