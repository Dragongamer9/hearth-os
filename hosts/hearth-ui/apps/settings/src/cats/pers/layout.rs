//! Desktop layout (the owner, Dec 22, 2026: "The desktop layout settings in setting app needs to be updated and changed as
//! well"): one page for how the whole desktop is laid out, on the one Blocks system. It had a drawing of the screen with
//! bars to drag things into, an editor of its own that knew half of what a bar can hold; everything is now edited where
//! it is, with Blocks: Edit with Blocks opens the editor on each place (your desktop, the bar and dock, Today, quick
//! settings, the lock screen, Game Mode), and Describe it opens it ready to type in. Here stay the ready-made layouts
//! with their pictures (the one in use marked) and yours, the bars (the main one and extra panels: edge, style, height,
//! hiding), The whole desktop (app menu, dock, window buttons), Share…, Open a layout file…, Back to (the layout), Save as
//! my own….
//!
//! Read with hosts/hearth-layout's library; every change is put in place by `hearth-layout apply-json` (checked,
//! Mantel's own settings merged, atomic, .bak, with Undo; red flag 9), off the window's thread. Opening the page writes
//! nothing.

use super::kit::{self, irow, Ic};
use super::Msg;
use crate::widgets::*;
use crate::App;
use hearth_layout::layout::{Bar, Layout, Panel, WindowButtons};
use hearth_ui::run;
use hearth_ui::ui::{self, glyph, t, t1, ts, G};
use hearth_ui::Pal;
use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::widget::{column, container, mouse_area, row, Canvas, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Task, Theme};
use serde_json::Value;

type E<'a> = Element<'a, Msg>;

#[derive(Debug, Clone)]
pub enum LMsg {
    Use(String),
    Did(run::Output),
    Empty,
    Sel(String),
    Edge(String),
    Style(String),
    Size(f32),
    SizeDone,
    Hide(bool),
    AddPanel(String),
    RemovePanel,
    AppMenu(String),
    Dock(&'static str),
    WinSide(&'static str),
    WinSet(&'static str),
    /// an editor opened on the desktop itself: what Mantel is asked (hearth-mantel-ipc call …)
    Open(&'static [&'static str]),
    Opened(run::Output),
    Share,
    OpenFile,
    Picked(run::Output),
    Naming(bool),
    Name(String),
    SaveAs,
}

#[derive(Default)]
pub struct Lay {
    pub all: Vec<(Layout, bool)>,
    pub cur: String,
    pub draft: Option<Layout>,
    pub base: String,
    pub sel: String,
    pub msg: String,
    pub bad: bool,
    pub naming: bool,
    pub name: String,
    /// keep the copy being changed when the list is read again (after a change), not after picking a layout
    pub keep: bool,
}

/// Reads the layouts (and today's desktop when none is in place).
pub fn open(st: &mut Lay) -> Task<Msg> {
    reload(st, false);
    st.sel = "main".into();
    st.msg.clear();
    Task::none()
}
fn reload(st: &mut Lay, keep: bool) {
    let (all, _) = hearth_layout::apply::all();
    st.cur = hearth_layout::apply::current();
    st.all = all;
    if keep && st.draft.is_some() {
        return;
    }
    if let Some((l, _)) = st.all.iter().find(|(l, _)| l.id == st.cur) {
        st.base = l.id.trim_end_matches("-mine").to_string();
        st.draft = Some(l.clone());
    } else if st.cur.ends_with("-mine") {
        st.base = st.cur.trim_end_matches("-mine").to_string();
        st.draft = Some(hearth_layout::apply::today(&st.cur, &format!("{} (your copy)", base_name(st))));
    } else {
        st.base.clear();
        st.draft = Some(hearth_layout::apply::today("mine", "Your desktop"));
    }
}
fn base_name(st: &Lay) -> String {
    st.all.iter().find(|(l, _)| l.id == st.base).map(|(l, _)| l.name.clone()).unwrap_or_default()
}
fn cmd(args: &[&str]) -> Vec<String> {
    std::iter::once("hearth-layout").chain(args.iter().copied()).map(String::from).collect()
}
fn spawn(c: Vec<String>) -> Task<Msg> {
    Task::perform(run::spawn(c), |o| Msg::Lay(LMsg::Did(o)))
}
fn commit(st: &Lay) -> Task<Msg> {
    match &st.draft {
        Some(d) => spawn(cmd(&["apply-json", &serde_json::to_string(d).unwrap_or_default()])),
        None => Task::none(),
    }
}
fn dstr<'a>(d: &'a Layout, k: &str) -> &'a str {
    d.desktop.get(k).and_then(Value::as_str).unwrap_or("")
}
fn set(d: &mut Layout, k: &str, v: &str) {
    if v.is_empty() {
        d.desktop.remove(k);
    } else {
        d.desktop.insert(k.into(), Value::String(v.into()));
    }
}
/// The main bar's blocks in one row, its middle and its end marked ("|centre", "|end").
fn set_main_tokens(d: &mut Layout, t: Vec<String>) {
    let i = t.iter().position(|x| x == "|centre").unwrap_or(t.len());
    let j = t.iter().position(|x| x == "|end").unwrap_or(t.len());
    let (i, j) = (i.min(j), i.max(j));
    let mut start: Vec<String> = t[..i].to_vec();
    let centre: Vec<String> = t[(i + 1).min(t.len())..j].iter().filter(|x| !x.starts_with('|')).cloned().collect();
    let end: Vec<String> = t[(j + 1).min(t.len())..].iter().filter(|x| !x.starts_with('|')).cloned().collect();
    start.retain(|x| !x.starts_with('|'));
    let placed: Vec<&String> = start.iter().chain(&centre).chain(&end).collect();
    if !placed.iter().any(|x| *x == "menu") {
        start.insert(0, "menu".into()); // the flame always stays
    }
    let placed: Vec<String> = start.iter().chain(&centre).chain(&end).cloned().collect();
    let hidden = hearth_layout::blocks::bar_items().map(|b| b.id.to_string()).filter(|x| !placed.contains(x) && x != "menu").collect();
    d.bar = Some(Bar { start, centre, end, hidden });
}
fn main_edge(d: &Layout) -> String {
    d.main_edge().to_string()
}
fn free_edges(d: &Layout) -> Vec<&'static str> {
    let m = main_edge(d);
    ["top", "left", "right", "bottom"].into_iter().filter(|e| *e != m && !(*e == "bottom" && d.dock_on()) && !d.panels.iter().any(|p| p.edge == *e)).collect()
}
fn panel_ix(st: &Lay) -> Option<usize> {
    st.sel.strip_prefix('p').and_then(|n| n.parse().ok())
}

pub fn update(st: &mut Lay, m: LMsg) -> Task<Msg> {
    // a change to the copy: made "your copy", then put in place
    fn change(st: &mut Lay, f: impl FnOnce(&mut Layout)) -> Task<Msg> {
        let base = base_name(st);
        st.keep = true;
        let Some(d) = st.draft.as_mut() else { return Task::none() };
        f(d);
        if !d.id.ends_with("-mine") && d.id != "mine" {
            d.id = format!("{}-mine", d.id);
            d.name = format!("{} (your copy)", if base.is_empty() { d.name.clone() } else { base });
        }
        commit(st)
    }
    match m {
        LMsg::Use(id) => {
            st.keep = false;
            return spawn(cmd(&["apply", &id])).chain(Task::done(Msg::Lay(LMsg::Sel("main".into()))));
        }
        LMsg::Did(o) => {
            if o.ok {
                st.msg.clear();
                st.bad = false;
                reload(st, st.keep);
                if o.out.starts_with("Saved") {
                    st.msg = "Saved with your layouts".into();
                }
            } else {
                st.msg = if o.err.trim().is_empty() { o.out.trim().to_string() } else { o.err.trim().to_string() };
                st.bad = true;
            }
        }
        LMsg::Empty => {
            st.base.clear();
            let mut d = Layout { format: 1, id: "empty-mine".into(), name: "My own layout".into(), about: String::new(), desktop: Default::default(), bar: None, panels: vec![], window_buttons: None, screen: None };
            set(&mut d, "barLayout", "one");
            set(&mut d, "barEdge", "bottom");
            set(&mut d, "dockFloat", "off");
            set(&mut d, "barStyle", "bar");
            set_main_tokens(&mut d, vec!["menu".into(), "|centre".into(), "|end".into()]);
            st.draft = Some(d);
            st.keep = true;
            return commit(st);
        }
        LMsg::Sel(k) => st.sel = k,
        LMsg::Edge(e) => {
            let ix = panel_ix(st);
            return change(st, |d| match ix {
                // (Liquid Glass sits at the bottom: another edge makes it one bar there)
                None if dstr(d, "barLayout") == "liquid" && e == "bottom" => {}
                None => {
                    set(d, "barLayout", "one");
                    set(d, "barEdge", &e);
                }
                Some(i) => {
                    if let Some(p) = d.panels.get_mut(i) {
                        p.edge = e.clone();
                    }
                }
            });
        }
        LMsg::Style(s) => {
            let ix = panel_ix(st);
            return change(st, |d| match ix {
                None => set(d, "barStyle", if s.is_empty() { "bar" } else { &s }),
                Some(i) => {
                    if let Some(p) = d.panels.get_mut(i) {
                        p.style = s.clone();
                    }
                }
            });
        }
        LMsg::Size(v) => {
            if let (Some(i), Some(d)) = (panel_ix(st), st.draft.as_mut()) {
                if let Some(p) = d.panels.get_mut(i) {
                    p.size = v.round() as u32;
                }
            }
        }
        LMsg::SizeDone => return change(st, |_| {}),
        LMsg::Hide(on) => {
            let ix = panel_ix(st);
            return change(st, |d| match ix {
                None => set(d, "dockMode", if on { "autohide" } else { "" }),
                Some(i) => {
                    if let Some(p) = d.panels.get_mut(i) {
                        p.auto_hide = on;
                    }
                }
            });
        }
        LMsg::AddPanel(e) => {
            let n = st.draft.as_ref().map(|d| d.panels.len()).unwrap_or(0);
            st.sel = format!("p{n}");
            return change(st, |d| d.panels.push(Panel { edge: e, items: vec!["menu".into(), "windows".into(), "spacer".into(), "clock".into()], size: 44, auto_hide: false, style: String::new() }));
        }
        LMsg::RemovePanel => {
            let ix = panel_ix(st);
            st.sel = "main".into();
            return change(st, |d| {
                if let Some(i) = ix {
                    if i < d.panels.len() {
                        d.panels.remove(i);
                    }
                }
            });
        }
        LMsg::AppMenu(v) => {
            kit_close(st);
            return change(st, |d| set(d, "appMenu", &v));
        }
        LMsg::Dock(v) => {
            return change(st, |d| {
                if v == "none" && dstr(d, "barLayout") == "liquid" {
                    set(d, "dockFloat", "");
                } else if v == "none" {
                    set(d, "barLayout", "one");
                    if dstr(d, "barEdge").is_empty() {
                        set(d, "barEdge", "bottom");
                    }
                    set(d, "dockFloat", "off");
                } else {
                    set(d, "dockFloat", "on");
                    set(d, "dockMode", if v == "hide" { "autohide" } else { "" });
                }
            })
        }
        LMsg::WinSide(s) => {
            return change(st, |d| {
                let all = d.window_buttons.as_ref().map(|w| w.buttons.len() > 1).unwrap_or(true);
                d.window_buttons = Some(WindowButtons { side: s.into(), buttons: buttons(s, all) });
            })
        }
        LMsg::WinSet(v) => {
            return change(st, |d| {
                let side = d.window_buttons.as_ref().map(|w| w.side.clone()).unwrap_or_else(|| "right".into());
                d.window_buttons = Some(WindowButtons { buttons: buttons(&side, v == "all"), side });
            })
        }
        LMsg::Open(what) => {
            st.msg.clear();
            let c: Vec<String> = ["hearth-mantel-ipc", "call"].iter().chain(what.iter()).map(|x| x.to_string()).collect();
            return Task::perform(run::spawn(c), |o| Msg::Lay(LMsg::Opened(o)));
        }
        LMsg::Opened(o) => {
            if !o.ok {
                st.msg = "Mantel isn't running here, so its editor can't open. Switch to Desktop Mode first.".into();
                st.bad = true;
            }
        }
        LMsg::Share => {
            let Some(d) = &st.draft else { return Task::none() };
            let home = std::env::var("HOME").unwrap_or_default();
            let f = format!("{home}/Documents/{}.hearth-layout.json", d.id);
            let json = serde_json::to_string_pretty(d).unwrap_or_default();
            let c = vec!["sh".into(), "-c".into(), r#"mkdir -p "$(dirname "$1")" && printf %s "$2" > "$1.tmp" && mv "$1.tmp" "$1" && xdg-open "$(dirname "$1")" >/dev/null 2>&1 & echo "Saved to share: $1""#.into(), "sh".into(), f, json];
            return Task::perform(run::spawn(c), |o| Msg::Lay(LMsg::Picked(run::Output { out: format!("#share {}", o.out), ..o })));
        }
        LMsg::OpenFile => {
            let c = kit::sh_t("if command -v kdialog >/dev/null; then kdialog --title 'Open a layout file' --getopenfilename \"$HOME\" '*.json'; elif command -v zenity >/dev/null; then zenity --file-selection --title='Open a layout file' --filename=\"$HOME/\" --file-filter='Layouts | *.json'; else exit 3; fi", 600);
            return Task::perform(run::spawn(c), |o| Msg::Lay(LMsg::Picked(o)));
        }
        LMsg::Picked(o) => {
            if let Some(s) = o.out.strip_prefix("#share ") {
                st.msg = if o.ok { format!("{} (anyone with Hearth OS can open it here)", s.trim()) } else { "Couldn't save it to share".into() };
                st.bad = !o.ok;
                return Task::none();
            }
            let f = o.out.trim().to_string();
            if o.ok && !f.is_empty() {
                return update(st, LMsg::Use(f));
            }
        }
        LMsg::Naming(on) => st.naming = on,
        LMsg::Name(s) => st.name = s,
        LMsg::SaveAs => {
            if st.name.trim().is_empty() {
                return Task::none();
            }
            st.naming = false;
            st.keep = true;
            return spawn(cmd(&["save", st.name.trim()]));
        }
    }
    Task::none()
}
fn kit_close(_st: &mut Lay) {}
fn buttons(side: &str, all: bool) -> Vec<String> {
    let v: &[&str] = match (side, all) {
        (_, false) => &["close"],
        ("left", true) => &["close", "iconify", "max"],
        _ => &["iconify", "max", "close"],
    };
    v.iter().map(|s| s.to_string()).collect()
}

// ---------------------------------------------------------------- the page
pub fn page(a: &App) -> E<'_> {
    let p = a.sh.p;
    let st = &a.pers.lay;
    let Some(d) = &st.draft else { return t("Reading your layouts…", sz(14.0), p.muted).into() };
    let yours = d.id.ends_with("-mine");
    let mut top = Row::new().spacing(10.0).align_y(iced::Center).push(
        container(t("Where the bars, the dock, the app menu and the window buttons go. Your look's colours stay as they are.", sz(14.0), p.muted)).width(Length::Fill),
    );
    top = top.push(btn(&p, "✨ Describe it…", ui::Kind::Normal, false, Some(Msg::Lay(LMsg::Open(&["describe", "open", "bar"])))));
    top = top.push(btn(&p, "Share…", ui::Kind::Normal, false, Some(Msg::Lay(LMsg::Share))));
    top = top.push(btn(&p, "Open a layout file…", ui::Kind::Normal, false, Some(Msg::Lay(LMsg::OpenFile))));
    if yours && !st.base.is_empty() {
        top = top.push(btn(&p, format!("Back to {}", base_name(st)), ui::Kind::Normal, false, Some(Msg::Lay(LMsg::Use(st.base.clone())))));
    }
    top = top.push(btn(&p, "Save as my own…", ui::Kind::Primary, false, Some(Msg::Lay(LMsg::Naming(true)))));
    // its parts (secs.rs Plain): the top, the layouts to pick from, the screen with its bars and the cards beside it
    let mut c = crate::secs::Plain::new(0).spacing(14.0).push(top);
    if st.naming {
        c = c.push(row![field(&p, "A name for this layout", &st.name, |s| Msg::Lay(LMsg::Name(s))).on_submit(Msg::Lay(LMsg::SaveAs)), btn(&p, "Save", ui::Kind::Primary, false, Some(Msg::Lay(LMsg::SaveAs))), btn(&p, "Cancel", ui::Kind::Normal, false, Some(Msg::Lay(LMsg::Naming(false))))].spacing(10.0));
    }
    if !st.msg.is_empty() {
        c = c.push(kit::said(&p, &st.msg, st.bad));
    }
    c = c.section("Edit with Blocks", places(&p));
    // the ready-made layouts and yours, with their pictures
    let mut g = Row::new().spacing(14.0);
    for (l, mine) in &st.all {
        let on = l.id == st.cur || d.id == format!("{}-mine", l.id);
        let label = format!("{}{}{}", l.name, if on { if d.id == format!("{}-mine", l.id) { " · your copy" } else { " · in use" } } else { "" }, if *mine { " (yours)" } else { "" });
        let pic = container(Canvas::new(Mini { lay: l.clone(), p }).width(Length::Fixed(170.0)).height(Length::Fixed(96.0)))
            .padding(3.0)
            .style(ui::boxed(Color::TRANSPARENT, p.r(10.0), Some((if on { p.accent } else { p.line }, if on { 2.0 } else { 1.0 }))));
        g = g.push(mouse_area(column![pic, if on { ts(label, sz(14.0), p.text) } else { t(label, sz(14.0), p.text) }].spacing(8.0).width(Length::Fixed(176.0))).on_press(Msg::Lay(LMsg::Use(l.id.clone()))).interaction(mouse::Interaction::Pointer));
    }
    let empty = container(t1("+", 30.0, p.muted)).center(Length::Fixed(176.0)).height(Length::Fixed(102.0)).style(ui::boxed(Color::TRANSPARENT, p.r(10.0), Some((p.line, 1.0))));
    g = g.push(mouse_area(column![empty, t("Start from empty", sz(14.0), p.text)].spacing(8.0)).on_press(Msg::Lay(LMsg::Empty)).interaction(mouse::Interaction::Pointer));
    c = c.section("Layouts to start from", g.wrap().vertical_spacing(14.0));

    c = c.section("The bars", bars(&p, st, d));
    c = c.section("The whole desktop", whole_card(&p, st, d));
    c.into()
}

/// Each place Blocks edits, as a card: a press opens the editor there, on the desktop itself.
const PLACES: &[(G, &str, &str, &[&str])] = &[
    (G::Display, "Your desktop", "Blocks on the desktop of the room you're in", &["blocks", "editSurf", "desktop"]),
    (G::Menu, "Bar and dock", "What's in the bar, where it is, how big", &["bardock", "open"]),
    (G::Bell, "Today", "The sheet with your notifications", &["blocks", "editSurf", "today"]),
    (G::Gear, "Quick settings", "Its switches and sliders", &["quick", "edit"]),
    (G::Shield, "Lock screen", "What shows before you sign in", &["blocks", "editSurf", "lock"]),
    (G::Pad, "Game Mode", "Hearth's own Game Mode home", &["blocks", "editSurf", "gamemode.home"]),
];

fn places<'a>(p: &Pal) -> E<'a> {
    let mut g = Row::new().spacing(12.0);
    for (icon, name, line, open) in PLACES {
        let face = row![
            glyph(*icon, p.accent, 22.0, 2.0),
            column![ts(*name, sz(15.0), p.text), t(*line, sz(12.5), p.muted)].spacing(2.0).width(Length::Fill),
            t1("Edit", sz(13.0), p.accent)
        ]
        .spacing(13.0)
        .align_y(iced::Center);
        let card = container(face).padding(Padding { top: 14.0, right: 16.0, bottom: 14.0, left: 16.0 }).width(Length::Fixed(sz(330.0))).style(ui::boxed(Pal::a(p.panel, 0.7), p.r(12.0), Some((p.line, 1.0))));
        g = g.push(mouse_area(card).on_press(Msg::Lay(LMsg::Open(open))).interaction(mouse::Interaction::Pointer));
    }
    column![
        g.wrap().vertical_spacing(12.0),
        kit::small(p, "Hearth's apps are edited the same way: right-click any part of one and pick Edit layout.")
    ]
    .spacing(12.0)
    .into()
}

/// The main bar and the extra panels: which one, a new one on a free edge, and the picked one's settings.
fn bars<'a>(p: &Pal, st: &Lay, d: &Layout) -> E<'a> {
    let mut which: Vec<(String, bool, Option<Msg>)> = vec![("The main bar".into(), st.sel == "main", Some(Msg::Lay(LMsg::Sel("main".into()))))];
    for (i, pn) in d.panels.iter().enumerate() {
        let k = format!("p{i}");
        which.push((format!("Panel {}", at_edge(&pn.edge)), st.sel == k, Some(Msg::Lay(LMsg::Sel(k)))));
    }
    let mut top = Row::new().spacing(10.0).align_y(iced::Center).push(seg(p, which));
    if d.panels.len() < 4 {
        for e in free_edges(d) {
            top = top.push(btn(p, format!("+ Panel {}", at_edge(e)), ui::Kind::Normal, false, Some(Msg::Lay(LMsg::AddPanel(e.to_string())))));
        }
    }
    column![top.wrap().vertical_spacing(10.0), panel_card(p, st, d)].spacing(12.0).into()
}
fn at_edge(e: &str) -> &'static str {
    match e {
        "top" => "at the top",
        "left" => "on the left",
        "right" => "on the right",
        _ => "at the bottom",
    }
}

fn card_<'a>(p: &Pal, title: &str, rows: Vec<E<'a>>) -> E<'a> {
    let mut c = Column::new().spacing(8.0).push(ts(title.to_string(), sz(16.0), p.text));
    for r in rows {
        c = c.push(r);
    }
    container(c).padding(14.0).width(Length::Fill).style(ui::boxed(Pal::a(p.panel, 0.7), p.r(12.0), Some((p.line, 1.0)))).into()
}

fn panel_card<'a>(p: &Pal, st: &Lay, d: &Layout) -> E<'a> {
    let pn = panel_ix(st).and_then(|i| d.panels.get(i));
    let edge = pn.map(|x| x.edge.clone()).unwrap_or_else(|| main_edge(d));
    let style = pn.map(|x| x.style.clone()).unwrap_or_else(|| if dstr(d, "barStyle") == "floating" { "floating".into() } else { String::new() });
    let mut rows: Vec<E<'a>> = vec![
        irow(p, Ic::G(G::Display), "Edge", "", seg(p, ["top", "bottom", "left", "right"].iter().map(|e| (titlecase(e), edge == *e, Some(Msg::Lay(LMsg::Edge(e.to_string()))))).collect())),
        irow(p, Ic::Window, "Style", "", seg(p, vec![
            ("Full width".into(), style.is_empty(), Some(Msg::Lay(LMsg::Style(String::new())))),
            ("Floating".into(), style == "floating", Some(Msg::Lay(LMsg::Style("floating".into())))),
            ("Centred".into(), style == "centred", if pn.is_some() { Some(Msg::Lay(LMsg::Style("centred".into()))) } else { None }),
        ])),
    ];
    match pn {
        Some(x) => rows.push(irow(p, Ic::Window, "Height", "", row![
            iced::widget::slider(28.0..=96.0, x.size as f32, |v| Msg::Lay(LMsg::Size(v))).step(1.0).on_release(Msg::Lay(LMsg::SizeDone)).width(Length::Fixed(sz(170.0))),
            t1(format!("{} px", x.size), sz(13.0), p.muted)
        ].spacing(10.0).align_y(iced::Center).into())),
        None => rows.push(kit::small(p, "Its size: Bar and dock › Bar size.")),
    }
    let hide = pn.map(|x| x.auto_hide).unwrap_or(dstr(d, "dockMode") == "autohide");
    rows.push(irow(p, Ic::Eye, "Hide until the pointer touches the edge", "", switch(p, hide, Some(Msg::Lay(LMsg::Hide(!hide))))));
    // what's in it, with the bar's own editor
    rows.push(irow(p, Ic::G(G::Grid), "What's in it", "Things to add, move or take out", btn(p, "Edit", ui::Kind::Normal, false, Some(Msg::Lay(LMsg::Open(if pn.is_some() { &["panels", "arrange", "panels"] } else { &["bardock", "open"] }))))));
    if pn.is_some() {
        rows.push(btn(p, "Remove this panel", ui::Kind::Danger, false, Some(Msg::Lay(LMsg::RemovePanel))));
    }
    card_(p, if pn.is_some() { "This panel" } else { "The main bar" }, rows)
}

fn whole_card<'a>(p: &Pal, _st: &Lay, d: &Layout) -> E<'a> {
    let am = dstr(d, "appMenu");
    let menus = [("", "Hearth"), ("start", "Start menu"), ("centred", "Centred"), ("tiles", "Tiles"), ("classic", "Classic")];
    let dock = if !d.dock_on() { "none" } else if dstr(d, "dockMode") == "autohide" { "hide" } else { "floating" };
    let wb = d.window_buttons.clone().unwrap_or(WindowButtons { side: "right".into(), buttons: buttons("right", true) });
    let all = wb.buttons.len() > 1;
    let rows: Vec<E<'a>> = vec![
        irow(p, Ic::Menu, "App menu", "", seg(p, menus.iter().map(|(v, l)| (l.to_string(), am == *v, Some(Msg::Lay(LMsg::AppMenu(v.to_string()))))).collect())),
        irow(p, Ic::G(G::Grid), "Dock", "", seg(p, vec![
            ("None".into(), dock == "none", Some(Msg::Lay(LMsg::Dock("none")))),
            ("Floating".into(), dock == "floating", Some(Msg::Lay(LMsg::Dock("floating")))),
            ("Hide".into(), dock == "hide", Some(Msg::Lay(LMsg::Dock("hide")))),
        ])),
        irow(p, Ic::Window, "Window buttons", "", row![
            seg(p, vec![("Left".into(), wb.side == "left", Some(Msg::Lay(LMsg::WinSide("left")))), ("Right".into(), wb.side != "left", Some(Msg::Lay(LMsg::WinSide("right"))))]),
            seg(p, vec![("Close".into(), !all, Some(Msg::Lay(LMsg::WinSet("close")))), ("All three".into(), all, Some(Msg::Lay(LMsg::WinSet("all"))))]),
        ].spacing(8.0).into()),
        kit::small(p, "Game Mode always stays in a panel, in every layout."),
    ];
    card_(p, "The whole desktop", rows)
}

fn titlecase(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ---------------------------------------------------------------- a layout drawn small (the gallery's pictures)
struct Mini {
    lay: Layout,
    p: Pal,
}
impl canvas::Program<Msg> for Mini {
    type State = ();
    fn draw(&self, _s: &(), r: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let (w, h) = (b.width, b.height);
        let p = &self.p;
        let th = (h * 0.065).max(5.0);
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, b.size(), p.r(8.0).into()), p.bg2);
        let dim = Pal::a(p.text, 0.13);
        let dot = Pal::a(p.text, 0.35);
        let mut strip = |f: &mut Frame, edge: &str, dots: Vec<String>, floats: bool| {
            let vert = edge == "left" || edge == "right";
            let g = if floats { 3.0 } else { 0.0 };
            let (x, y, sw, sh) = match edge {
                "top" => (g, g, w - g * 2.0, th),
                "bottom" => (g, h - th - g, w - g * 2.0, th),
                "left" => (g, g, th, h - g * 2.0),
                _ => (w - th - g, g, th, h - g * 2.0),
            };
            f.fill(&Path::rounded_rectangle(Point::new(x, y), Size::new(sw, sh), (if floats { th / 2.0 } else { 0.0 }).into()), dim);
            let mut at = 2.0;
            for d in dots.iter().take(18) {
                let len = if d == "spacer" { th * 2.0 } else { th - 4.0 };
                if at + len > if vert { sh } else { sw } {
                    break;
                }
                let c = if d == "menu" || d == "gamemode" { p.accent } else if d == "spacer" { Color::TRANSPARENT } else { dot };
                let (dx, dy) = if vert { (x + 2.0, y + at) } else { (x + at, y + 2.0) };
                f.fill(&Path::rounded_rectangle(Point::new(dx, dy), if vert { Size::new(th - 4.0, len) } else { Size::new(len, th - 4.0) }, 1.5.into()), c);
                at += len + 2.0;
            }
        };
        let l = &self.lay;
        let bar = l.bar.clone().unwrap_or(Bar { start: vec!["menu".into()], end: vec!["network".into(), "volume".into(), "battery".into()], ..Default::default() });
        let mut dots = bar.start.clone();
        dots.push("spacer".into());
        dots.extend(bar.centre.clone());
        dots.push("spacer".into());
        dots.extend(bar.end.clone());
        dots.push("gamemode".into());
        let pill = dstr(l, "barLayout") == "liquid";
        if !pill {
            strip(&mut f, l.main_edge(), dots, dstr(l, "barStyle") == "floating");
        }
        for pn in &l.panels {
            strip(&mut f, &pn.edge, pn.items.clone(), !pn.style.is_empty());
        }
        if pill {
            // Liquid Glass: one floating pill in the middle
            let (pw, ph) = (w * 0.62, th * 1.4);
            let (x, y) = ((w - pw) / 2.0, h - ph - 5.0);
            f.fill(&Path::rounded_rectangle(Point::new(x, y), Size::new(pw, ph), (ph / 2.0).into()), Pal::a(p.text, 0.2));
            let r = (th - 3.0) / 2.0;
            for i in 0..9 {
                let c = if i == 0 || i == 8 { p.accent } else { dot };
                f.fill(&Path::circle(Point::new(w / 2.0 + (i as f32 - 4.0) * (r * 2.0 + 3.0), y + ph / 2.0), r), c);
            }
        }
        if l.dock_on() {
            let dw = w * 0.3;
            f.fill(&Path::rounded_rectangle(Point::new((w - dw) / 2.0, h - th * 1.2 - 4.0), Size::new(dw, th * 1.2), (th * 0.6).into()), Pal::a(p.text, 0.18));
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lay() -> Layout {
        serde_json::from_str(r#"{"format":1,"id":"plasma","name":"Plasma-style","desktop":{"barLayout":"one","barEdge":"bottom","dockFloat":"off"},"bar":{"start":["menu"],"end":["tray","network"]}}"#).unwrap()
    }

    #[test]
    fn the_main_bar_keeps_its_flame_and_marks() {
        let mut d = lay();
        let b = d.bar.clone().unwrap();
        let mut t = b.start.clone();
        t.push("|centre".into());
        t.extend(b.centre.clone());
        t.push("|end".into());
        t.extend(b.end.clone());
        assert_eq!(t, ["menu", "|centre", "|end", "tray", "network"]);
        set_main_tokens(&mut d, vec!["|centre".into(), "search".into(), "|end".into(), "tray".into()]);
        let b = d.bar.clone().unwrap();
        assert_eq!(b.start, ["menu"], "the flame comes back by itself");
        assert_eq!(b.centre, ["search"]);
        assert!(b.hidden.contains(&"network".to_string()));
        assert!(hearth_layout::layout::check(&d).is_empty(), "{:?}", hearth_layout::layout::check(&d));
    }

    #[test]
    fn every_place_opens_the_one_editor() {
        // the owner, Dec 22: everything under the new Blocks system; this page has no editor of its own any more
        assert_eq!(PLACES.len(), 6);
        for (_, name, _, open) in PLACES {
            assert!(["blocks", "bardock", "quick"].contains(&open[0]), "{name}");
        }
        assert!(!include_str!("layout.rs").contains(concat!("LMsg::", "Drag(")));
    }

    #[test]
    fn a_change_makes_it_your_copy_and_keeps_the_bars_things() {
        let mut l = lay();
        l.bar.as_mut().unwrap().end = vec!["weather".into(), "space#a1".into(), "own:lights".into(), "network".into()];
        let mut st = Lay { draft: Some(l), sel: "main".into(), ..Default::default() };
        let _ = update(&mut st, LMsg::Edge("top".into()));
        let d = st.draft.unwrap();
        assert!(d.id.ends_with("-mine"));
        assert_eq!(d.bar.as_ref().unwrap().end, ["weather", "space#a1", "own:lights", "network"]);
        assert!(hearth_layout::layout::check(&d).is_empty(), "{:?}", hearth_layout::layout::check(&d));
    }

    #[test]
    fn free_edges_leave_the_bar_and_the_dock() {
        let d = lay();
        assert_eq!(free_edges(&d), ["top", "left", "right"]);
        let split: Layout = serde_json::from_str(r#"{"format":1,"id":"x","name":"X"}"#).unwrap();
        assert_eq!(free_edges(&split), ["left", "right"]);
    }
}
