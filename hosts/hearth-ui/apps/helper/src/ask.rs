//! Hearth's own yes/no window (`hearth-helper ask <question file>`, opened only by tools::ask): shows the person, on
//! the PC itself, exactly what an AI is about to run when it touches how the PC starts, a disk's partitions, or would
//! delete the whole home folder. The answer is the exit code: only the Yes button is a yes. Closing the window, Esc
//! and No are a No; three minutes with no answer is "nobody answered". No key says Yes, so a stray Enter can't.

use hearth_helper::tools::ask::{NO, NOBODY, WAIT, YES};
use hearth_oss_kit_a::{self as k, Ch, Sz};
use hearth_ui::app::{self, win};
use hearth_ui::ui::TitleMsgs;
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::widget::{column, row, scrollable, Column, Row};
use iced::{Element, Length, Subscription, Task};

#[derive(Debug, Clone)]
enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Theme,
    Yes,
    No,
    Key(KEvent),
    Drag,
    Resize(iced::window::Direction),
}

struct App {
    describe: hearth_ui::describe::Describe,
    p: hearth_ui::Pal,
    what: String,
    detail: String,
    ai: String,
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => return a.describe.update(dm).map(Msg::Describe),
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Yes => std::process::exit(YES),
        Msg::No | Msg::Key(KEvent::KeyPressed { key: Key::Named(Named::Escape), .. }) => std::process::exit(NO),
        Msg::Key(_) => {}
        Msg::Drag => return win::drag(),
        Msg::Resize(d) => return win::resize(d),
    }
    Task::none()
}

fn view(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let mut c: Column<'_, Msg> = Column::new().spacing(12.0).padding(k::pad(18.0, 24.0, 18.0, 24.0));
    c = c.push(k::h1(&p, format!("{} wants to run this on your PC", a.ai)));
    c = c.push(k::para(k::RED, a.what.clone(), 14.0));
    let shown: Column<'_, Msg> = column![k::cap(&p, "Exactly what would be run"), k::para(p.text, a.detail.clone(), 13.0)].spacing(6.0);
    c = c.push(k::card_fit(&p, shown));
    c = c.push(k::mu(&p, "Only say Yes if you asked for this and know what it does. It can't be undone by Hearth. No, Esc or closing this window runs nothing.", 12.0));
    let buttons: Row<'_, Msg> = row![k::fill(), k::chip(&p, "No, don't run it", Ch::Acc, Sz::Md, Some(Msg::No)), k::chip(&p, "Yes, run it", Ch::Plain, Sz::Md, Some(Msg::Yes))].spacing(10.0).align_y(iced::Center);
    let body: Column<'_, Msg> = column![scrollable(c).height(Length::Fill), iced::widget::container(buttons).padding(k::pad(0.0, 24.0, 16.0, 24.0))];
    let bar = k::Bar {
        letters: "H",
        from: k::rgb("#ffa861"),
        to: k::rgb("#d9541e"),
        title: "Hearth Helper is asking",
        line: String::new(),
        middle: None,
        right: vec![],
        msgs: TitleMsgs { drag: Msg::Drag, maximize: Msg::Drag, minimize: None, close: Msg::No },
        open: Msg::Describe(hearth_ui::describe::DMsg::Open),
    };
    k::window(&p, &a.describe, bar, body.into(), ("Hearth Helper", "A yes or no before something that could stop this PC starting"), Msg::Resize, Msg::Describe)
}

fn subscription(_a: &App) -> Subscription<Msg> {
    Subscription::batch([Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme), iced::keyboard::listen().map(Msg::Key)])
}

/// Opens the question in `file` and never comes back: the process ends with the answer.
pub fn run(file: &std::path::Path) -> ! {
    let q: serde_json::Value = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let get = |k: &str| q.get(k).and_then(serde_json::Value::as_str).unwrap_or("").to_string();
    let (what, detail, ai) = (get("what"), get("detail"), get("ai"));
    if detail.is_empty() {
        // nothing to show means nothing to say yes to
        eprintln!("hearth-helper ask: the question couldn't be read");
        std::process::exit(1);
    }
    let _ = std::thread::Builder::new().name("hearth-helper-ask-wait".into()).stack_size(64 * 1024).spawn(|| {
        std::thread::sleep(WAIT);
        std::process::exit(NOBODY);
    });
    let w = app::window("hearth-helper", (620.0, 420.0), (460.0, 320.0));
    let made = iced::application(
        move || (App { describe: hearth_ui::describe::Describe::new("helper", "Hearth Helper"), p: hearth_ui::theme::load(), what: what.clone(), detail: detail.clone(), ai: if ai.is_empty() { "An AI".to_string() } else { ai.clone() } }, Task::none()),
        update,
        view,
    )
    .title(|_: &App| hearth_ui::words::shown("Hearth Helper is asking".to_string().into()).into_owned())
    .subscription(subscription)
    .theme(|a: &App| app::iced_theme(&a.p))
    .window(w)
    .default_font(app::INTER)
    .run();
    if let Err(e) = made {
        eprintln!("hearth-helper ask: the window couldn't open: {e}");
        std::process::exit(1);
    }
    // the window was closed some other way: that's a No
    std::process::exit(NO);
}
