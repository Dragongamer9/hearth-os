//! Hearth Files' controller view (the approved board docs/mockups/controller-views/24-files.png, checklist
//! docs/mockups/checklists/controller-views.md): Here, Places, Recent and Drives (rustyfiles board 8's names), drawn with the shared kit
//! (hearth_oss_kit_a::tv). Open a file or folder (A), select several (X), the file's own menu (Y: Open, Copy, Cut,
//! Move to…, Rename, Delete and the rest, the same menu as a right-click), its questions (rename with the on-screen
//! keyboard, delete?) answered with A and B, B back up. It switches on by itself when a controller is used and back
//! with the mouse, touch or keys.

use crate::app::{App, Msg, Overlay};
use crate::model::THIS_PC;
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, size_words, E};
use hearth_ui::ui::{t, tb};
use iced::widget::text::Wrapping;
use iced::widget::{column, container, image, stack, text_input, Column, Row, Space};
use iced::{Length, Task};

/// The pages (rustyfiles board 8; the owner, Dec 2: its names over board 24's): the folder you're in, your places
/// (home, favourites, quick access, network shares), recent files, and your drives (This PC).
const NAMES: [&str; 4] = ["Here", "Places", "Recent", "Drives"];
/// The rename / new-name field, so the on-screen keyboard types into it.
pub const FIELD: &str = "files-tv-field";

/// Places: the left menu's own places (not the folders under them), with where each is in the list.
fn places(a: &App) -> Vec<(usize, String, String)> {
    a.places.iter().enumerate().filter(|(_, n)| n.depth == 0 && !n.label.is_empty() && n.kind != "heading").map(|(i, n)| (i, n.label.clone(), n.path.clone())).collect()
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        1 => places(a).len(),
        2 => a.recent.len(),
        _ => a.entries.len(),
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::TvToastOff);
    }
    if !a.look.on {
        return first;
    }
    // a menu or a question open: the D-pad moves in it, A picks or says yes, B closes it
    if let Some(ov) = &a.overlay {
        let r = match ov {
            Overlay::Menu(m) => {
                let n = m.items.len();
                let ok: Vec<usize> = (0..n).filter(|i| !m.items[*i].sep && !m.items[*i].heading).collect();
                let pos = ok.iter().position(|i| *i == a.tv_menu).unwrap_or(0);
                match b {
                    P::Up | P::Down if !ok.is_empty() => {
                        a.tv_menu = ok[if b == P::Up { pos.saturating_sub(1) } else { (pos + 1).min(ok.len() - 1) }];
                        hearth_ui::follow::follow()
                    }
                    P::A => {
                        let i = a.tv_menu;
                        crate::app::update(a, Msg::MenuPick(i))
                    }
                    P::B | P::Y => crate::app::update(a, Msg::MenuClose),
                    _ => Task::none(),
                }
            }
            Overlay::Input(_) => match b {
                P::A => crate::app::update(a, Msg::DlgOk),
                P::Y => {
                    hearth_ui::run::open_keyboard();
                    iced::widget::operation::focus(FIELD)
                }
                P::B => crate::app::update(a, Msg::DlgCancel),
                _ => Task::none(),
            },
            _ => match b {
                P::A => crate::app::update(a, Msg::DlgOk),
                P::B => crate::app::update(a, Msg::DlgCancel),
                _ => Task::none(),
            },
        };
        return Task::batch([first, r]);
    }
    let n = rows(a);
    // the folder as tiles (board 24): ◀ ▶ move along a row, ▲ ▼ a row up or down
    if (a.tv_page == 0 || a.tv_page == 3) && n > 0 && !a.in_archive() && matches!(b, P::Left | P::Right | P::Up | P::Down) {
        let f = a.look.focus;
        let to = match b {
            P::Left => f.saturating_sub(1),
            P::Right => (f + 1).min(n - 1),
            P::Up => f.saturating_sub(COLS),
            _ => (f + COLS).min(n - 1),
        };
        a.look.focus = to;
        a.cur = to;
        return Task::batch([first, hearth_ui::follow::follow()]);
    }
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            a.look.focus = 0;
            match i {
                3 => crate::app::update(a, Msg::Go(THIS_PC.into())),
                _ => Task::none(),
            }
        }
        Did::Close => crate::app::update(a, Msg::Close),
        Did::Moved => {
            if a.tv_page == 0 || a.tv_page == 3 {
                a.cur = a.look.focus;
            }
            hearth_ui::follow::follow()
        }
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

/// Board 8's ☰ on a file inside an archive: DirectLook, Extract here, Send with Ferry, Rename several, Show disk usage.
const ARC_MORE: [(&str, &str); 5] = [("preview", "DirectLook"), ("arc-extract-here", "Extract here"), ("ferry-send", "Send with Ferry"), ("batchrename", "Rename several"), ("tv-du", "Show disk usage")];

fn arc_menu(a: &App) -> crate::app::Menu {
    let name = a.entries.get(a.look.focus).map(|e| e.name.clone()).unwrap_or_default();
    crate::app::Menu {
        title: format!("☰ {name}"),
        items: ARC_MORE.iter().map(|(id, l)| crate::app::MenuItem::new(id, l)).collect(),
        at: iced::Point::ORIGIN,
        sel: 0,
        short: false,
        width: 0.0,
    }
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    // inside an archive (rustyfiles board 8): Y extracts, X picks, ☰ its menu
    if a.tv_page == 0 && a.in_archive() {
        match b {
            P::Y => {
                a.cur = f;
                return crate::menus::run_menu(a, "arc-extract-here");
            }
            P::Menu => {
                a.cur = f;
                a.overlay = Some(Overlay::Menu(arc_menu(a)));
                a.tv_menu = 0;
                return Task::none();
            }
            _ => {}
        }
    }
    match (a.tv_page, b) {
        (0 | 3, P::A) => {
            a.look.focus = 0;
            // a drive opens on Here
            a.tv_page = 0;
            a.activate(f)
        }
        (1, P::A) => match places(a).get(f).map(|x| x.0) {
            Some(k) => {
                a.tv_page = 0;
                a.look.focus = 0;
                a.open_place(k)
            }
            None => Task::none(),
        },
        (0 | 3, P::X) => {
            if let Some(e) = a.entries.get(f) {
                let p = e.path.clone();
                if !a.marked.remove(&p) {
                    a.marked.insert(p);
                }
            }
            Task::none()
        }
        (0 | 3, P::Y) => {
            a.cur = f;
            a.open_menu(false);
            a.tv_menu = match &a.overlay {
                Some(Overlay::Menu(m)) => (0..m.items.len()).find(|i| !m.items[*i].sep && !m.items[*i].heading).unwrap_or(0),
                _ => 0,
            };
            Task::none()
        }
        (0 | 3, P::Menu) => crate::menus::command(a, "paste"),
        (2, P::A) => match a.recent.get(f).map(|e| if e.where_.is_empty() { e.path.clone() } else { e.where_.clone() }) {
            Some(dir) => {
                a.tv_page = 0;
                a.look.focus = 0;
                crate::app::update(a, Msg::Quick(dir))
            }
            None => Task::none(),
        },

        (_, P::B) => {
            a.look.focus = 0;
            if a.tv_page == 1 || a.tv_page == 2 {
                a.tv_page = 0;
                return Task::none();
            }
            if !a.marked.is_empty() {
                a.marked.clear();
                return Task::none();
            }
            crate::app::update(a, Msg::Back)
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

/// How many tiles in a row (board 24).
const COLS: usize = 3;

/// One tile: the picture (or the folder's colour), its name and what it is along the bottom.
fn tile<'a>(a: &'a App, fit: Fit, e: &crate::model::Entry, sel: bool, picked: bool) -> E<'a, Msg> {
    let p = a.p;
    let h = if fit.compact { 120.0 } else { 170.0 };
    let pic: E<'a, Msg> = match a.thumbs.get(&e.path).and_then(|t| t.1.as_ref()) {
        Some(hd) => image(hd.clone()).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(h)).into(),
        None => {
            let tint = if e.dir { hearth_ui::Pal::mix(p.panel, rgb("#4a6b9a"), 0.55) } else { hearth_ui::Pal::mix(p.panel, p.accent, 0.18) };
            container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(hearth_ui::ui::boxed(tint, 0.0, None)).into()
        }
    };
    let sub = if e.dir { "Folder".to_string() } else { size_words(e.size) };
    let lab = container(column![tb(format!("{}{}", if picked { "✓ " } else { "" }, e.name), fit.s(16.0), p.text).wrapping(Wrapping::None), t(sub, fit.s(12.0), p.muted).wrapping(Wrapping::None)].spacing(1.0))
        .width(Length::Fill)
        .height(Length::Fixed(h))
        .align_y(iced::alignment::Vertical::Bottom)
        .padding(12.0);
    let c: E<'a, Msg> = container(stack![pic, lab]).clip(true).width(Length::FillPortion(1)).style(hearth_ui::ui::boxed(p.panel, p.r(14.0), Some((if sel { p.accent } else { p.line }, if sel { 3.0 } else { 1.0 })))).into();
    if sel {
        hearth_ui::follow::focused(c)
    } else {
        c
    }
}

/// What a file inside an archive is, in a word (board 8: folder, program · 18.2 MB, app shortcut, picture · 84 KB).
fn arc_kind(e: &crate::model::Entry) -> String {
    if e.dir {
        return "folder".into();
    }
    let n = e.name.to_lowercase();
    let k = if n.ends_with(".desktop") {
        return "app shortcut".into();
    } else if !e.name.contains('.') && e.name.chars().any(|c| c.is_lowercase()) {
        "program"
    } else {
        match crate::model::kind_of(e) {
            "image" => "picture",
            "text" => "text",
            "video" => "video",
            "audio" => "sound",
            "archive" => "archive",
            "app" => "program",
            "doc" => "document",
            _ => "file",
        }
    };
    format!("{k} · {}", size_words(e.size))
}

/// Inside an archive (rustyfiles board 8): its items, ☰'s menu and DirectLook beside them.
fn archive_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let kind = a.listing.as_ref().map(|l| crate::arc::kind_words(&crate::arc::split(&l.path).map(|x| x.0).unwrap_or_default())).unwrap_or("ZIP archive");
    let short = kind.split(' ').next().unwrap_or("ZIP").to_string();
    let mut c = Column::new().push(tv::label(&p, fit, &format!("Inside the {short} · {} items", a.entries.len())));
    for (i, e) in a.entries.iter().enumerate() {
        let picked = a.marked.contains(&e.path);
        c = c.push(tv::line(&p, fit, a.look.focus == i, format!("{}{}", if picked { "✓ " } else { "" }, e.name), tv::value(&p, fit, arc_kind(e))));
    }
    if a.entries.is_empty() {
        c = c.push(tv::words(&p, fit, if a.loading { "Looking…" } else { "Nothing in it." }));
    }
    (tv::tile(&p, fit, false, tv::list(c)), Some(Space::new().into()), vec![("A", "Open"), ("Y", "Extract"), ("X", "Pick"), ("☰", "More")])
}

/// Board 8's right side inside an archive: ☰'s menu (lit when it's open) and DirectLook's look at the picked file.
fn archive_side<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let open = matches!(a.overlay, Some(Overlay::Menu(_)));
    let menu: E<'a, Msg> = match &a.overlay {
        Some(Overlay::Menu(m)) => {
            let mut c = Column::new().spacing(6.0).push(tv::label(&p, fit, &m.title));
            for (i, it) in m.items.iter().enumerate() {
                c = c.push(tv::line(&p, fit, a.tv_menu == i, it.label.clone(), tv::value(&p, fit, "")));
            }
            c.into()
        }
        _ => {
            let m = arc_menu(a);
            let mut c = Column::new().spacing(6.0).push(tv::label(&p, fit, &m.title));
            for it in &m.items {
                c = c.push(tv::line(&p, fit, false, it.label.clone(), tv::value(&p, fit, "")));
            }
            c.into()
        }
    };
    let cur = a.entries.get(a.look.focus);
    let h = if fit.compact { 120.0 } else { 170.0 };
    let pic: E<'a, Msg> = match cur.and_then(|e| a.thumbs.get(&e.path)).and_then(|t| t.1.as_ref()) {
        Some(hd) => image(hd.clone()).content_fit(iced::ContentFit::Cover).width(Length::Fill).height(Length::Fixed(h)).into(),
        None => {
            let g = iced::gradient::Linear::new(iced::Radians(2.4)).add_stop(0.0, rgb("#1f5a48")).add_stop(1.0, rgb("#0f1f1a"));
            container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(move |_: &iced::Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(g))), border: iced::Border { radius: 10.0.into(), ..Default::default() }, ..Default::default() }).into()
        }
    };
    let look = column![tv::label(&p, fit, "DirectLook"), pic, iced::widget::row![tv::hint(&p, fit, "◀", "", false), tv::hint(&p, fit, "▶", "the next file ·", false), tv::hint(&p, fit, "B", "close", false)].spacing(6.0).align_y(iced::Center)].spacing(10.0);
    tv::tiles(vec![tv::tile(&p, fit, open, menu), tv::tile(&p, fit, false, look)])
}

fn folder_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    if a.in_archive() {
        return archive_page(a, fit);
    }
    let name = a.listing.as_ref().map(|l| l.name.clone()).unwrap_or_else(|| if a.on_this_pc() { "This PC".into() } else { "Home".into() });
    let mut c = Column::new().spacing(12.0).push(tv::label(&p, fit, &format!("{name} · {} items", a.entries.len())));
    for (ri, chunk) in a.entries.chunks(COLS).enumerate() {
        let mut r = Row::new().spacing(12.0);
        for (j, e) in chunk.iter().enumerate() {
            let i = ri * COLS + j;
            r = r.push(tile(a, fit, e, a.look.focus == i, a.marked.contains(&e.path)));
        }
        for _ in chunk.len()..COLS {
            r = r.push(Space::new().width(Length::FillPortion(1)));
        }
        c = c.push(r);
    }
    if a.entries.is_empty() {
        c = c.push(tv::words(&p, fit, if a.loading { "Looking…" } else { "Nothing here." }));
    }
    let c = Column::new().push(tv::tile(&p, fit, false, c));
    let cur = a.entries.get(a.look.focus);
    let mut t = column![tv::label(&p, fit, &cur.map(|e| e.name.clone()).unwrap_or_default())].spacing(8.0);
    for (w, v) in [("Open", ""), ("Copy", ""), ("Move to…", ""), ("Rename", "the keyboard opens"), ("Delete", "to the Trash")] {
        t = t.push(tv::line(&p, fit, false, w, tv::value(&p, fit, v)));
    }
    t = t.push(tv::buttons(&p, fit, &[("A", "Open"), ("X", "Select")], Some(0)));
    t = t.push(tv::words(&p, fit, format!("Y: its menu (all of these and more){}", if a.marked.is_empty() { String::new() } else { format!(" · {} selected", a.marked.len()) })));
    (tv::list(c), Some(tv::tiles(vec![tv::tile(&p, fit, true, t)])), vec![("A", "Open"), ("X", "Select"), ("Y", "Menu")])
}

fn recent_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Recent"));
    for (i, e) in a.recent.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, e.name.clone(), e.where_.clone(), tv::value(&p, fit, e.opened.clone())));
    }
    (tv::list(c), None, vec![("A", "Go to it")])
}

fn places_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Places"));
    let n = places(a);
    for (i, (_, l, path)) in n.iter().enumerate() {
        c = c.push(tv::line2(&p, fit, a.look.focus == i, l.clone(), path.clone(), tv::value(&p, fit, "")));
    }
    if n.is_empty() {
        c = c.push(tv::words(&p, fit, "Your places show here."));
    }
    (tv::list(c), None, vec![("A", "Open it")])
}

/// The open menu or question, over the right side.
fn overlay<'a>(a: &'a App, fit: Fit) -> Option<E<'a, Msg>> {
    let p = a.p;
    let ov = a.overlay.as_ref()?;
    let inner: E<'a, Msg> = match ov {
        Overlay::Menu(m) => {
            let mut c = Column::new().spacing(4.0).push(tv::label(&p, fit, if m.title.is_empty() { "Menu" } else { &m.title }));
            for (i, it) in m.items.iter().enumerate() {
                if it.sep || it.heading {
                    continue;
                }
                c = c.push(tv::line(&p, fit, a.tv_menu == i, it.label.clone(), tv::value(&p, fit, it.key.clone())));
            }
            c.push(tv::words(&p, fit, "A picks · B closes")).into()
        }
        Overlay::Input(inp) => {
            let field = text_input("", &inp.text).id(FIELD).on_input(Msg::DlgText).on_submit(Msg::DlgOk).secure(inp.secret).size(fit.s(18.0)).padding(12.0);
            column![tv::label(&p, fit, &inp.title), tv::item(&p, fit, true, field), tv::buttons(&p, fit, &[("A", inp.ok.as_str()), ("Y", "Keyboard")], Some(0)), tv::words(&p, fit, "B cancels")].spacing(10.0).into()
        }
        Overlay::Confirm(cf) => column![tv::label(&p, fit, &cf.title), tv::words(&p, fit, cf.text.clone()), tv::buttons(&p, fit, &[("A", cf.ok.as_str()), ("B", "Cancel")], Some(0))].spacing(10.0).into(),
        _ => column![tv::label(&p, fit, "Open on the keyboard-and-mouse view"), tv::words(&p, fit, "A goes on · B closes it")].spacing(10.0).into(),
    };
    Some(tv::tiles(vec![tv::tile(&p, fit, true, inner)]))
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => places_page(a, fit),
            2 => recent_page(a, fit),
            _ => folder_page(a, fit),
        };
        // inside an archive (board 8) ☰'s menu and DirectLook stay on the right; a question still shows over them
        let right = if a.tv_page == 0 && a.in_archive() && !matches!(a.overlay, Some(Overlay::Input(_)) | Some(Overlay::Confirm(_))) { Some(archive_side(a, fit)) } else { overlay(a, fit).or(right) };
        let sub = if a.on_home() {
            "Home".to_string()
        } else if a.on_this_pc() {
            "This PC".to_string()
        } else {
            let home = hearth_ui::paths::home().display().to_string();
            let rel = a.path.strip_prefix(&home).map(|r| format!("Home{}", r.replace('/', " › "))).unwrap_or_else(|| a.path.replace('/', " › "));
            rel
        };
        Frame { mark: ("FI", rgb("#5ec8ff"), rgb("#2a7fb8")), name: "Hearth Files", sub, pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.note.clone() }
    })
}
