//! Hearth Files' columns (docs/mockups/whole-themes/mac-1-desktop.webp): the folders you came through on the left, the
//! folder you're in, and what's inside the folder that's picked, each a column. Any theme can use it (View › Columns);
//! the Mac style opens with it. The folder you're in is the app's own list (picking, dragging, renaming, menus as in
//! every view); the others are read beside it, in the background, and only while they're shown.

use crate::app::{App, Msg, View, ROW_H};
use crate::backend::{self, Reply};
use crate::icons::{ico, Ic};
use crate::model::{self, parent_of, Entry};
use hearth_ui::ui::{self, t1, vline};
use hearth_ui::Pal;
use iced::widget::{container, mouse_area, scrollable, Column, Row, Space};
use iced::{mouse, Element, Length, Padding, Size, Task};

pub const COL_W: f32 = 230.0;
/// How tall a line is: a Mac's are a little taller.
pub fn row_h() -> f32 {
    if hearth_ui::theme::os() == hearth_ui::theme::Os::Mac { 30.0 } else { ROW_H }
}

#[derive(Debug, Clone, Default)]
pub struct Columns {
    /// The other columns' folders as last read.
    lists: Vec<(String, Vec<Entry>)>,
    asked: Vec<String>,
}

impl Columns {
    /// The folder was read again (a refresh, a change, another folder): so are the columns beside it.
    pub fn again(&mut self) {
        self.asked.clear();
    }
}

#[derive(Debug, Clone)]
pub enum CMsg {
    Read(String, Reply),
    /// An item of another column: its folder, its path and whether it's a folder
    Pick(String, String, bool),
}

/// The folders left of the one you're in: its parents up to your home (or the top), the nearest last.
pub fn before(path: &str, home: &str, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut p = path.trim_end_matches('/').to_string();
    while out.len() < most && p.len() > 1 && p != home {
        p = parent_of(&p);
        out.insert(0, p.clone());
    }
    out
}

/// Those folders for the folder you're in: a Mac starts at the place of yours it's in (Documents), not above it.
fn left_of(a: &App, most: usize) -> Vec<String> {
    let mut l = before(&a.path, &a.home, most);
    if hearth_ui::theme::os() == hearth_ui::theme::Os::Mac {
        if let Some((_, top)) = crate::themed::place_of(a, &a.path) {
            l.retain(|p| model::under(p, &top));
        }
    }
    l
}

/// The folder that's picked, whose inside shows on the right.
fn after(a: &App) -> Option<String> {
    a.current().filter(|e| e.dir && a.has_focus_sel() && a.marked.len() < 2).map(|e| e.path.clone())
}

fn shown(a: &App) -> bool {
    a.shown_view() == View::Columns && a.path.starts_with('/')
}

fn most(a: &App) -> usize {
    ((a.win.0 - 520.0) / COL_W).floor().clamp(0.0, 3.0) as usize
}

/// Reads the columns that are shown and not read yet (nothing when another view is open).
pub fn sync(a: &mut App) -> Task<Msg> {
    if !shown(a) {
        a.columns = Columns::default();
        return Task::none();
    }
    let mut want = left_of(a, most(a));
    want.extend(after(a));
    a.columns.lists.retain(|(p, _)| want.contains(p));
    a.columns.asked.retain(|p| want.contains(p));
    let mut v = Vec::new();
    for p in want {
        if a.columns.asked.contains(&p) {
            continue;
        }
        a.columns.asked.push(p.clone());
        let q = p.clone();
        v.push(Task::perform(backend::call(backend::a(&["list", &p]), 30), move |r| Msg::Columns(CMsg::Read(q.clone(), r))));
    }
    Task::batch(v)
}

pub fn update(a: &mut App, m: CMsg) -> Task<Msg> {
    match m {
        CMsg::Read(p, r) => {
            if !a.columns.asked.contains(&p) {
                return Task::none();
            }
            // a folder that can't be read shows as an empty column; opening it says why
            let mut v = if r.ok() { model::Listing::from_json(&r.value).entries } else { Vec::new() };
            if !a.hidden {
                v.retain(|e| !e.name.starts_with('.'));
            }
            v.sort_by(|x, y| y.dir.cmp(&x.dir).then_with(|| model::natural(&x.name, &y.name)));
            a.columns.lists.retain(|(q, _)| *q != p);
            a.columns.lists.push((p, v));
        }
        CMsg::Pick(folder, path, dir) => {
            let name = path.rsplit('/').next().unwrap_or("").to_string();
            // right of you: into that folder with the item picked; left of you: that item's folder, or into it
            let inside = folder.starts_with(a.path.trim_end_matches('/')) && folder.len() > a.path.trim_end_matches('/').len();
            if inside {
                a.touched = true;
                return a.navigate(&folder, &name);
            }
            return if dir { a.navigate(&path, "") } else { a.navigate(&folder, &name) };
        }
    }
    Task::none()
}

fn line<'a>(p: &Pal, e: &Entry, show_ext: bool, on: bool, icon: Element<'a, Msg>) -> Element<'a, Msg> {
    let icon = crate::themed::list_icon(p, e, 16.0, if on { p.ink } else { p.text }).unwrap_or(icon);
    let name = model::shown_name(e, show_ext);
    let mut r = Row::new().spacing(8.0).align_y(iced::Center).push(icon).push(container(t1(name, 13.5, if on { p.ink } else { p.text })).width(Length::Fill).clip(true));
    if e.dir {
        r = r.push(ico(Ic::ChevRight, if on { p.ink } else { p.muted }, 9.0));
    }
    let bg = if on { p.accent } else { iced::Color::TRANSPARENT };
    container(r).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 }).width(Length::Fill).height(Length::Fixed(row_h())).center_y(Length::Fixed(row_h())).style(ui::boxed(bg, p.r(5.0), None)).into()
}

fn side<'a>(a: &'a App, folder: &str, lit: Option<&str>) -> Element<'a, Msg> {
    let p = a.p;
    let mut c = Column::new().padding(Padding { top: 6.0, right: 6.0, bottom: 6.0, left: 6.0 }).width(Length::Fixed(COL_W));
    if let Some((_, l)) = a.columns.lists.iter().find(|(q, _)| q == folder) {
        if l.is_empty() {
            c = c.push(container(t1("Nothing in here", 13.0, p.muted)).padding(8.0));
        }
        // (a folder with thousands of files: the first ones; opening it shows them all)
        for e in l.iter().take(400) {
            let on = lit == Some(e.path.as_str());
            let el = line(&p, e, a.show_ext, on, crate::view::small_icon(a, e));
            c = c.push(mouse_area(el).on_press(Msg::Columns(CMsg::Pick(folder.to_string(), e.path.clone(), e.dir))).interaction(mouse::Interaction::Pointer));
        }
    }
    scrollable(c).height(Length::Fill).into()
}

/// The folder you're in, drawn a screenful at a time.
fn here(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let total = a.entries.len();
    let rh = row_h();
    if total == 0 {
        let say = if a.loading { "" } else if a.query.is_empty() { "Nothing in here" } else { "Nothing here matches" };
        return mouse_area(container(t1(say, 13.0, p.muted)).padding(14.0).width(Length::Fill).height(Length::Fill)).on_press(Msg::BgPress).on_right_press(Msg::BgRight).into();
    }
    iced::widget::responsive(move |size: Size| {
        a.area.set((size.width, size.height));
        a.cols.set(1);
        let first = ((a.scroll_y / rh).floor() as usize).saturating_sub(4).min(total);
        let last = (((a.scroll_y + size.height) / rh).ceil() as usize + 4).min(total);
        let mut c = Column::new().padding(6.0);
        if first > 0 {
            c = c.push(Space::new().height(Length::Fixed(first as f32 * rh)));
        }
        for i in first..last {
            let e = &a.entries[i];
            let on = a.marked.contains(&e.path) || (a.marked.is_empty() && i == a.cur && a.has_focus_sel());
            c = c.push(crate::view::column_item(a, e, i, line(&p, e, a.show_ext, on, crate::view::small_icon(a, e))));
        }
        if last < total {
            c = c.push(Space::new().height(Length::Fixed((total - last) as f32 * rh)));
        }
        crate::view::column_scroller(a, c.into())
    })
    .into()
}

pub fn view(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let left = left_of(a, most(a));
    let mut r = Row::new().height(Length::Fill);
    for (i, f) in left.iter().enumerate() {
        let lit = left.get(i + 1).cloned().unwrap_or_else(|| a.path.trim_end_matches('/').to_string());
        r = r.push(side(a, f, Some(&lit))).push(vline(p.line));
    }
    match after(a) {
        None if crate::themed::on() && crate::themed::preview(a).is_some() => {
            let show = crate::themed::preview(a).unwrap_or_else(|| Space::new().into());
            r.push(container(here(a)).width(Length::Fixed(COL_W)).height(Length::Fill)).push(vline(p.line)).push(show).into()
        }
        Some(f) => r.push(container(here(a)).width(Length::Fixed(COL_W)).height(Length::Fill)).push(vline(p.line)).push(side(a, &f, None)).push(Space::new().width(Length::Fill)).into(),
        None => r.push(container(here(a)).width(Length::Fill).max_width(if a.details_pane { COL_W * 1.6 } else { COL_W * 2.0 }).height(Length::Fill)).push(Space::new().width(Length::Fill)).into(),
    }
}

/// Where you are, at the foot of the window: each folder a step you can press ("Documents › Iron Horizon › Models").
pub fn path_line(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let mut steps = left_of(a, 12);
    steps.push(a.path.clone());
    let n = steps.len();
    let mut r = Row::new().spacing(6.0).align_y(iced::Center);
    for (i, s) in steps.into_iter().enumerate().skip(n.saturating_sub(5)) {
        let label = a.title_of(&s);
        r = r.push(mouse_area(t1(label, 13.0, p.muted)).on_press(Msg::Quick(s)).interaction(mouse::Interaction::Pointer));
        if i + 1 < n {
            r = r.push(t1("›", 13.0, p.muted));
        }
    }
    r.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_on_the_left() {
        let h = "/home/me";
        assert_eq!(before("/home/me/Documents/Iron Horizon/Models", h, 2), vec!["/home/me/Documents", "/home/me/Documents/Iron Horizon"]);
        assert_eq!(before("/home/me/Documents", h, 3), vec!["/home/me"], "nothing above your home");
        assert_eq!(before("/home/me", h, 3), Vec::<String>::new());
        assert_eq!(before("/mnt/a", h, 3), vec!["/", "/mnt"]);
        assert_eq!(before("/", h, 3), Vec::<String>::new());
    }
}
