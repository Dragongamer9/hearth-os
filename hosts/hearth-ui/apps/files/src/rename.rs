//! Rename several at once (docs/mockups/checklists/files-rustyfiles.md, board 3; rustyfiles' bulk rename, made
//! Hearth's): F2 with more than one picked. Steps in order, each movable and removable (find and replace, a number,
//! the case, some text, the date taken), every new name shown before anything changes, a clash stops it, and one
//! Undo puts them all back. The renames go through temporary names first, so "b → a, a → b" swaps work, and back
//! again if one fails half way. Nothing is renamed until Rename N is pressed.

use crate::app::{App, Msg, Op, Overlay};
use crate::model::{base, parent_of};
use hearth_ui::ui::{self, btn, t, t1, tb, ts, Kind};
use hearth_ui::Pal;
use iced::widget::{column, container, row, scrollable, text_input, Column, Row, Space};
use iced::{Color, Element, Length, Task};

type El<'a> = Element<'a, Msg>;

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Replace { find: String, with: String, case: bool, whole: bool, pattern: bool },
    Number { end: bool, from: String, digits: u32, style: usize },
    Case { kind: usize },
    Text { text: String, front: bool },
    Date { front: bool },
}

/// How a number looks: " (01)", " 01", "-01", "_01".
const STYLES: [(&str, &str); 4] = [(" (", ")"), (" ", ""), ("-", ""), ("_", "")];
const CASES: [&str; 4] = ["Each Word Starts Big", "all small", "ALL BIG", "First word only"];

impl Step {
    fn title(&self) -> &'static str {
        match self {
            Step::Replace { .. } => "Find and replace",
            Step::Number { .. } => "Add a number",
            Step::Case { .. } => "Change case",
            Step::Text { .. } => "Add text",
            Step::Date { .. } => "Add the date taken",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Bulk {
    /// The items being renamed, in the order shown.
    pub items: Vec<String>,
    pub steps: Vec<Step>,
    pub on: usize,
    pub ext_too: bool,
    /// Names already in the folder (a new name may not take one of the others').
    pub there: Vec<String>,
    /// The date each picture was taken (or the file's date): "2026-11-21".
    pub dates: Vec<String>,
    pub adding: bool,
}

#[derive(Debug, Clone)]
pub enum RMsg {
    Add(usize),
    AddMenu,
    Remove(usize),
    Up(usize),
    Pick(usize),
    Text(usize, u8, String),
    Flip(usize, u8),
    ExtToo,
    Go,
    Cancel,
}

/// F2 with several picked: the dialog, starting with one Find and replace step.
pub fn open(a: &mut App, items: Vec<String>) -> Task<Msg> {
    let there = a.listing.as_ref().map(|l| l.entries.iter().map(|e| e.name.clone()).collect()).unwrap_or_default();
    let dates = items.iter().map(|p| taken(p)).collect();
    a.bulk = Some(Bulk { items, steps: vec![Step::Replace { find: String::new(), with: String::new(), case: false, whole: false, pattern: false }], on: 0, ext_too: false, there, dates, adding: false });
    a.overlay = Some(Overlay::Rename);
    Task::none()
}

/// When a photo was taken (EXIF), else the file's own date, as 2026-11-21.
fn taken(p: &str) -> String {
    if let Some((y, m, d)) = crate::thumbs::exif_date(p) {
        return format!("{y:04}-{m:02}-{d:02}");
    }
    let t = std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
    let l = hearth_ui::time::local(t);
    format!("{:04}-{:02}-{:02}", l.year, l.mon + 1, l.day)
}

fn split_ext(name: &str, is_dir: bool) -> (String, String) {
    if is_dir {
        return (name.to_string(), String::new());
    }
    match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    }
}

fn case_of(s: &str, kind: usize) -> String {
    match kind {
        1 => s.to_lowercase(),
        2 => s.to_uppercase(),
        3 => {
            let low = s.to_lowercase();
            let mut c = low.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => low,
            }
        }
        _ => s
            .split(' ')
            .map(|w| {
                let low = w.to_lowercase();
                let mut c = low.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// One name through every step (i: its place in the list, from 0).
pub fn apply(b: &Bulk, i: usize, name: &str, is_dir: bool) -> Result<String, String> {
    let (mut stem, ext) = if b.ext_too { (name.to_string(), String::new()) } else { split_ext(name, is_dir) };
    for s in &b.steps {
        match s {
            Step::Replace { find, with, case, whole, pattern } => {
                if find.is_empty() {
                    continue;
                }
                if *pattern {
                    let re = regex::RegexBuilder::new(&if *whole { format!("^(?:{find})$") } else { find.clone() }).case_insensitive(!case).build().map_err(|_| "That pattern isn't right".to_string())?;
                    stem = re.replace_all(&stem, with.as_str()).into_owned();
                } else if *whole {
                    if if *case { stem == *find } else { stem.to_lowercase() == find.to_lowercase() } {
                        stem = with.clone();
                    }
                } else if *case {
                    stem = stem.replace(find.as_str(), with);
                } else {
                    let re = regex::RegexBuilder::new(&regex::escape(find)).case_insensitive(true).build().map_err(|_| "That text can't be found".to_string())?;
                    stem = re.replace_all(&stem, regex::NoExpand(with)).into_owned();
                }
            }
            Step::Number { end, from, digits, style } => {
                let n = from.trim().parse::<u64>().unwrap_or(1) + i as u64;
                let num = format!("{n:0width$}", width = *digits as usize);
                let (pre, post) = STYLES[(*style).min(STYLES.len() - 1)];
                stem = if *end { format!("{stem}{pre}{num}{post}") } else { format!("{num} {stem}") };
            }
            Step::Case { kind } => stem = case_of(&stem, *kind),
            Step::Text { text, front } => stem = if *front { format!("{text}{stem}") } else { format!("{stem}{text}") },
            Step::Date { front } => {
                let d = b.dates.get(i).cloned().unwrap_or_default();
                stem = if *front { format!("{d} {stem}") } else { format!("{stem} {d}") };
            }
        }
    }
    let out = format!("{}{ext}", stem.trim());
    if out.is_empty() || out == "." || out == ".." || out.contains('/') || out.contains('\0') {
        return Err("That name can't be used".into());
    }
    Ok(out)
}

/// Every item's new name, and what's wrong with it (empty when nothing).
pub fn plan(b: &Bulk) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = b
        .items
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let name = base(p);
            let dir = std::path::Path::new(p).is_dir();
            match apply(b, i, &name, dir) {
                Ok(n) => (name, n, String::new()),
                Err(e) => (name.clone(), name, e),
            }
        })
        .collect();
    let olds: Vec<String> = out.iter().map(|x| x.0.clone()).collect();
    for i in 0..out.len() {
        if !out[i].2.is_empty() {
            continue;
        }
        let new = out[i].1.clone();
        let taken_there = b.there.iter().any(|t| *t == new && !olds.contains(t));
        let twice = out.iter().enumerate().any(|(j, o)| j != i && o.1 == new);
        if taken_there {
            out[i].2 = "same name as one already there".into();
        } else if twice {
            out[i].2 = "two would get this name".into();
        }
    }
    out
}

/// The renames, through temporary names, put back if one fails.
fn run(items: Vec<String>, names: Vec<String>) -> Result<Vec<(String, String)>, String> {
    let mut temps = vec![];
    let pid = std::process::id();
    for (k, p) in items.iter().enumerate() {
        let t = format!("{}/.hearth-rename-{pid}-{k}", parent_of(p));
        if let Err(e) = std::fs::rename(p, &t) {
            for (t, p) in temps.iter().rev() {
                let _ = std::fs::rename(t, p);
            }
            return Err(format!("Couldn't rename “{}”: {e}", base(p)));
        }
        temps.push((t, p.clone()));
    }
    let mut done = vec![];
    for (k, (t, p)) in temps.iter().enumerate() {
        let to = format!("{}/{}", parent_of(p), names[k]);
        if let Err(e) = std::fs::rename(t, &to) {
            // back as they were: the ones done, then the ones still under a temporary name
            for (from, to) in done.iter().rev() {
                let _ = std::fs::rename(to, from);
            }
            for (t, p) in temps.iter().skip(k) {
                let _ = std::fs::rename(t, p);
            }
            return Err(format!("Couldn't rename “{}”: {e}", base(p)));
        }
        done.push((p.clone(), to));
    }
    Ok(done)
}

pub fn update(a: &mut App, m: RMsg) -> Task<Msg> {
    let Some(b) = a.bulk.as_mut() else { return Task::none() };
    match m {
        RMsg::AddMenu => b.adding = !b.adding,
        RMsg::Add(k) => {
            b.adding = false;
            b.steps.push(match k {
                0 => Step::Replace { find: String::new(), with: String::new(), case: false, whole: false, pattern: false },
                1 => Step::Number { end: true, from: "1".into(), digits: 2, style: 0 },
                2 => Step::Case { kind: 0 },
                3 => Step::Text { text: String::new(), front: false },
                _ => Step::Date { front: true },
            });
            b.on = b.steps.len() - 1;
        }
        RMsg::Remove(i) => {
            if i < b.steps.len() {
                b.steps.remove(i);
                b.on = b.on.min(b.steps.len().saturating_sub(1));
            }
        }
        RMsg::Up(i) => {
            if i > 0 && i < b.steps.len() {
                b.steps.swap(i, i - 1);
                b.on = i - 1;
            }
        }
        RMsg::Pick(i) => b.on = i,
        RMsg::Text(i, f, v) => {
            if let Some(s) = b.steps.get_mut(i) {
                match (s, f) {
                    (Step::Replace { find, .. }, 0) => *find = v,
                    (Step::Replace { with, .. }, 1) => *with = v,
                    (Step::Number { from, .. }, 0) => *from = v.chars().filter(|c| c.is_ascii_digit()).take(6).collect(),
                    (Step::Text { text, .. }, 0) => *text = v,
                    _ => {}
                }
            }
        }
        RMsg::Flip(i, f) => {
            if let Some(s) = b.steps.get_mut(i) {
                match (s, f) {
                    (Step::Replace { case, .. }, 0) => *case = !*case,
                    (Step::Replace { whole, .. }, 1) => *whole = !*whole,
                    (Step::Replace { pattern, .. }, 2) => *pattern = !*pattern,
                    (Step::Number { end, .. }, 0) => *end = !*end,
                    (Step::Number { digits, .. }, 1) => *digits = *digits % 4 + 1,
                    (Step::Number { style, .. }, 2) => *style = (*style + 1) % STYLES.len(),
                    (Step::Case { kind }, 0) => *kind = (*kind + 1) % CASES.len(),
                    (Step::Text { front, .. }, 0) | (Step::Date { front }, 0) => *front = !*front,
                    _ => {}
                }
            }
        }
        RMsg::ExtToo => b.ext_too = !b.ext_too,
        RMsg::Cancel => {
            a.bulk = None;
            a.overlay = None;
        }
        RMsg::Go => {
            let pl = plan(b);
            if pl.iter().any(|x| !x.2.is_empty()) {
                return Task::none();
            }
            let items = b.items.clone();
            let names: Vec<String> = pl.iter().map(|x| x.1.clone()).collect();
            let (items, names): (Vec<String>, Vec<String>) = items.into_iter().zip(names).filter(|(p, n)| base(p) != *n).unzip();
            a.bulk = None;
            a.overlay = None;
            if items.is_empty() {
                return a.say("Nothing changes with these steps", false);
            }
            return match run(items, names) {
                Ok(done) => {
                    let n = done.len();
                    let first = done.first().map(|d| base(&d.1)).unwrap_or_default();
                    a.push_undo(Op::Renames { pairs: done });
                    a.marked.clear();
                    let s = a.say(&format!("Renamed {n} item{}", if n == 1 { "" } else { "s" }), false);
                    let p = a.path.clone();
                    Task::batch(vec![s, a.load(&p, &first, false)])
                }
                Err(e) => {
                    let p = a.path.clone();
                    let s = a.say(&e, true);
                    Task::batch(vec![s, a.load(&p, "", false)])
                }
            };
        }
    }
    Task::none()
}

/// Undo (or redo) a rename of several: back through temporary names, so swaps work.
pub fn undo(pairs: &[(String, String)], is_undo: bool) -> Result<(), String> {
    let (items, names): (Vec<String>, Vec<String>) = pairs.iter().map(|(from, to)| if is_undo { (to.clone(), base(from)) } else { (from.clone(), base(to)) }).unzip();
    run(items, names).map(|_| ())
}

fn link<'a>(p: &Pal, s: &str, m: Option<Msg>) -> El<'a> {
    let c = p.accent;
    let mut b = iced::widget::button(t1(s.to_string(), 13.5, c)).padding([3.0, 6.0]).style(|_, _| iced::widget::button::Style { background: None, ..Default::default() });
    if let Some(m) = m {
        b = b.on_press(m);
    }
    b.into()
}

fn chip<'a>(p: &Pal, label: String, on: bool, m: Msg) -> El<'a> {
    let (bg, fg, line) = if on { (Pal::a(p.accent, 0.18), p.text, Pal::a(p.accent, 0.5)) } else { (Color::TRANSPARENT, p.muted, p.line) };
    iced::widget::button(t1(label, 12.5, fg)).on_press(m).padding([4.0, 10.0]).style(move |_, _| iced::widget::button::Style { background: Some(bg.into()), text_color: fg, border: iced::Border { radius: 12.0.into(), width: 1.0, color: line }, ..Default::default() }).into()
}

fn field<'a>(p: &Pal, hint: &str, v: &str, f: impl Fn(String) -> Msg + 'a) -> El<'a> {
    let pp = *p;
    text_input(hint, v)
        .on_input(f)
        .size(13.5)
        .padding([6.0, 9.0])
        .style(move |_, s| text_input::Style {
            background: Pal::mix(pp.bg, Color::BLACK, 0.2).into(),
            border: iced::Border { radius: 7.0.into(), width: 1.0, color: if matches!(s, text_input::Status::Focused { .. }) { pp.accent } else { pp.line } },
            icon: pp.muted,
            placeholder: pp.muted,
            value: pp.text,
            selection: Pal::a(pp.accent, 0.35),
        })
        .into()
}

fn step_card<'a>(a: &'a App, b: &'a Bulk, i: usize, s: &'a Step) -> El<'a> {
    let p = a.p;
    let r = |m: RMsg| Msg::Rename(m);
    let mut body = Column::new().spacing(6.0).push(tb(s.title(), 14.0, p.text));
    match s {
        Step::Replace { find, with, case, whole, pattern } => {
            body = body
                .push(row![field(&p, "Find", find, move |v| Msg::Rename(RMsg::Text(i, 0, v))), t1("→", 14.0, p.accent), field(&p, "Replace with", with, move |v| Msg::Rename(RMsg::Text(i, 1, v)))].spacing(8.0).align_y(iced::Center))
                .push(row![chip(&p, "match case".into(), *case, r(RMsg::Flip(i, 0))), chip(&p, "whole name".into(), *whole, r(RMsg::Flip(i, 1))), chip(&p, "use a pattern (.*)".into(), *pattern, r(RMsg::Flip(i, 2)))].spacing(6.0));
        }
        Step::Number { end, from, digits, style } => {
            let (pre, post) = STYLES[*style];
            let look = format!("“{pre}{:0w$}{post}”", from.parse::<u64>().unwrap_or(1), w = *digits as usize);
            body = body.push(
                row![
                    chip(&p, if *end { "at the end".into() } else { "in front".into() }, true, r(RMsg::Flip(i, 0))),
                    t1("from", 13.0, p.muted),
                    container(field(&p, "1", from, move |v| Msg::Rename(RMsg::Text(i, 0, v)))).width(Length::Fixed(64.0)),
                    chip(&p, format!("{digits} digit{}", if *digits == 1 { "" } else { "s" }), true, r(RMsg::Flip(i, 1))),
                    chip(&p, look, true, r(RMsg::Flip(i, 2))),
                ]
                .spacing(6.0)
                .align_y(iced::Center),
            );
        }
        Step::Case { kind } => body = body.push(chip(&p, CASES[*kind].into(), true, r(RMsg::Flip(i, 0)))),
        Step::Text { text, front } => {
            body = body.push(row![chip(&p, if *front { "in front".into() } else { "at the end".into() }, true, r(RMsg::Flip(i, 0))), field(&p, "The text", text, move |v| Msg::Rename(RMsg::Text(i, 0, v)))].spacing(8.0).align_y(iced::Center));
        }
        Step::Date { front } => {
            body = body
                .push(row![chip(&p, if *front { "in front".into() } else { "at the end".into() }, true, r(RMsg::Flip(i, 0))), t1(b.dates.first().cloned().unwrap_or_default(), 13.0, p.muted)].spacing(8.0).align_y(iced::Center))
                .push(t1("from the picture, the file date when there is none", 12.5, p.muted));
        }
    }
    let lit = b.on == i;
    let tools = row![
        if i > 0 { El::from(link(&p, "↑", Some(r(RMsg::Up(i))))) } else { Space::new().width(Length::Fixed(10.0)).into() },
        link(&p, "✕", Some(r(RMsg::Remove(i)))),
    ]
    .spacing(10.0);
    let card = row![t1(format!("{}", i + 1), 13.0, p.muted).width(Length::Fixed(18.0)), body.width(Length::Fill), tools].spacing(10.0);
    let bg = if lit { Pal::a(p.accent, 0.12) } else { Color::TRANSPARENT };
    let line = if lit { p.accent } else { p.line };
    iced::widget::mouse_area(container(card).padding(12.0).width(Length::Fill).style(ui::boxed(bg, p.r(10.0), Some((line, 1.0))))).on_press(r(RMsg::Pick(i))).into()
}

/// The dialog (board 3).
pub fn dialog(a: &App) -> El<'_> {
    let p = a.p;
    let Some(b) = &a.bulk else { return Space::new().into() };
    let r = |m: RMsg| Msg::Rename(m);
    let mut left = Column::new().spacing(10.0).width(Length::Fixed(520.0)).push(ts(format!("Rename {} items", b.items.len()), 22.0, p.text));
    for (i, s) in b.steps.iter().enumerate() {
        left = left.push(step_card(a, b, i, s));
    }
    left = left.push(btn(&p, "+ Add a step ▾", Kind::Normal, false, Some(r(RMsg::AddMenu))));
    if b.adding {
        let mut m = Column::new().spacing(2.0);
        for (k, n) in ["Find and replace", "Add a number", "Change case", "Add text", "Add the date taken"].iter().enumerate() {
            m = m.push(link(&p, n, Some(r(RMsg::Add(k)))));
        }
        left = left.push(container(m).padding(10.0).style(ui::boxed(p.panel2, p.r(8.0), Some((p.line, 1.0)))));
    }
    left = left.push(Space::new().height(Length::Fill)).push(
        row![t1("The extensions stay as they are unless you tick", 13.0, p.muted), chip(&p, if b.ext_too { "✓ Change extensions too".into() } else { "Change extensions too".into() }, b.ext_too, r(RMsg::ExtToo))].spacing(8.0).align_y(iced::Center),
    );
    let pl = plan(b);
    let clashes = pl.iter().filter(|x| !x.2.is_empty()).count();
    let mut list = Column::new().spacing(4.0).push(row![t1("Now", 12.5, p.muted).width(Length::FillPortion(10)), Space::new().width(Length::Fixed(28.0)), t1("After", 12.5, p.muted).width(Length::FillPortion(14))]);
    for (old, new, bad) in pl.iter().take(200) {
        let c = if bad.is_empty() { p.text } else { p.danger };
        let after: El = if bad.is_empty() { t1(new.clone(), 13.5, c).into() } else { row![t1(new.clone(), 13.5, c), t1(format!(" · {bad}"), 12.5, c)].into() };
        list = list.push(row![t1(old.clone(), 13.5, p.muted).width(Length::FillPortion(10)), t1("→", 14.0, p.accent).width(Length::Fixed(28.0)), container(after).width(Length::FillPortion(14))].align_y(iced::Center));
    }
    if pl.len() > 200 {
        list = list.push(t1(format!("and {} more", pl.len() - 200), 12.5, p.muted));
    }
    let n = b.items.len();
    let mut foot = Row::new().spacing(10.0).align_y(iced::Center);
    if clashes > 0 {
        foot = foot.push(t1(format!("{clashes} clash{}: fix {} to rename", if clashes == 1 { "" } else { "es" }, if clashes == 1 { "it" } else { "them" }), 13.5, p.danger));
    }
    foot = foot.push(Space::new().width(Length::Fill)).push(btn(&p, "Cancel", Kind::Normal, false, Some(r(RMsg::Cancel)))).push(btn(&p, format!("Rename {n}"), Kind::Primary, false, if clashes == 0 { Some(r(RMsg::Go)) } else { None }));
    let right = column![t("Before → after", 13.0, p.muted), scrollable(list).height(Length::Fill), foot].spacing(10.0).width(Length::Fill);
    let body = row![scrollable(left).height(Length::Fill), right].spacing(26.0);
    let (w, h) = a.area.get();
    container(body).padding(24.0).width(Length::Fixed((w + 300.0).clamp(760.0, 1340.0))).height(Length::Fixed((h * 0.9).clamp(420.0, 800.0))).style(ui::boxed(p.panel, p.r(14.0), Some((p.line, 1.0)))).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(steps: Vec<Step>) -> Bulk {
        Bulk { items: (0..3).map(|i| format!("/x/IMG_04{i}.jpg")).collect(), steps, dates: vec!["2026-11-21".into(); 3], ..Default::default() }
    }

    #[test]
    fn the_boards_steps_make_its_names() {
        let bk = b(vec![
            Step::Replace { find: "IMG_".into(), with: "Night Express ".into(), case: false, whole: false, pattern: false },
            Step::Number { end: true, from: "1".into(), digits: 2, style: 0 },
            Step::Case { kind: 0 },
            Step::Date { front: true },
        ]);
        let pl = plan(&bk);
        assert_eq!(pl[0].1, "2026-11-21 Night Express 040 (01).jpg");
        assert_eq!(pl[2].1, "2026-11-21 Night Express 042 (03).jpg");
    }

    #[test]
    fn a_clash_is_found() {
        let mut bk = b(vec![Step::Replace { find: ".*".into(), with: "same".into(), case: false, whole: false, pattern: true }]);
        let pl = plan(&bk);
        assert!(pl.iter().all(|x| !x.2.is_empty()), "{pl:?}");
        bk.steps = vec![Step::Text { text: "x".into(), front: true }];
        bk.there = vec!["xIMG_041.jpg".into()];
        let pl = plan(&bk);
        assert_eq!(pl[1].2, "same name as one already there");
    }
}
