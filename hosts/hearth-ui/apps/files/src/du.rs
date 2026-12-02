//! Folder sizes and what takes the space (docs/mockups/checklists/files-rustyfiles.md, board 6; rustyfiles' folder
//! sizes and disk usage, made Hearth's). "Calculate size" on a folder adds it up once and it's remembered (Files'
//! cache, ~/.cache/hearth/files/sizes.json: a cache, not a setting); "Show disk usage" on a folder or a drive opens a
//! page (`usage:` + the folder) listing what's in it biggest first, beside a treemap you can click through. Adding up
//! runs on a thread of its own, stays on the drive it started on and never follows links; nothing runs at rest.

use crate::app::{App, Msg};
use crate::backend::Reply;
use crate::model::{self, base};
use hearth_ui::ui::t1;
use iced::widget::canvas::{self, Frame, Geometry, Path, Text};
use iced::widget::{column, container, row, Column, Space};
use iced::{mouse, Color, Element, Length, Point, Rectangle, Renderer, Size, Task, Theme};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path as FsPath, PathBuf};

type El<'a> = Element<'a, Msg>;

pub const PREFIX: &str = "usage:";

#[derive(Debug, Clone)]
pub enum DuMsg {
    /// A row: picked (for Move to Trash); picked again, it opens.
    Pick(String),
    Into(String),
    Again,
    Up,
}

/// A disk-usage page's folder, or None for any other place.
pub fn folder_of(p: &str) -> Option<&str> {
    p.strip_prefix(PREFIX)
}

fn cache_file() -> PathBuf {
    let c = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    c.join("hearth/files/sizes.json")
}

/// The folder sizes worked out before: path → [bytes, when].
pub fn remembered() -> HashMap<String, (u64, i64)> {
    let v: Value = std::fs::read(cache_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    v.as_object().map(|m| m.iter().filter_map(|(k, x)| Some((k.clone(), (x.get(0)?.as_u64()?, x.get(1).and_then(Value::as_i64).unwrap_or(0))))).collect()).unwrap_or_default()
}

fn remember(found: &[(String, u64)]) {
    let f = cache_file();
    let mut m: Map<String, Value> = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let now = hearth_ui::time::now();
    for (p, s) in found {
        m.insert(p.clone(), json!([s, now]));
    }
    // the most recent 5000 only
    if m.len() > 5000 {
        let mut v: Vec<(String, Value)> = m.into_iter().collect();
        v.sort_by_key(|(_, x)| -x.get(1).and_then(Value::as_i64).unwrap_or(0));
        v.truncate(5000);
        m = v.into_iter().collect();
    }
    let _ = std::fs::create_dir_all(f.parent().unwrap_or(FsPath::new("/tmp")));
    let part = f.with_extension("json.part");
    if std::fs::write(&part, Value::Object(m).to_string()).is_ok() {
        let _ = std::fs::rename(&part, &f);
    }
}

/// Everything below `p`, on its own drive, links not followed.
fn size_of(p: &FsPath, dev: u64) -> u64 {
    let Ok(md) = std::fs::symlink_metadata(p) else { return 0 };
    if md.file_type().is_symlink() || md.dev() != dev {
        return 0;
    }
    if !md.is_dir() {
        return md.blocks() * 512;
    }
    let mut total = md.blocks() * 512;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            total += size_of(&e.path(), dev);
        }
    }
    total
}

fn bg<F: FnOnce() -> Reply + Send + 'static>(f: F) -> impl std::future::Future<Output = Reply> + Send + 'static {
    crate::arc::bg(move || {
        // the lowest priority: adding up a drive never makes the PC lag
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, 0, 19);
        }
        f()
    })
}

/// Calculate size: one folder (or several), remembered.
pub fn calculate(paths: Vec<String>) -> impl std::future::Future<Output = Reply> + Send + 'static {
    bg(move || {
        let found: Vec<(String, u64)> = paths
            .iter()
            .map(|p| {
                let dev = std::fs::metadata(p).map(|m| m.dev()).unwrap_or(0);
                (p.clone(), size_of(FsPath::new(p), dev))
            })
            .collect();
        remember(&found);
        Reply { value: json!({"sizes": found.iter().map(|(p, s)| json!([p, s])).collect::<Vec<_>>()}), err: String::new() }
    })
}

/// Show disk usage: what's in `dir`, biggest first, with the drive's used and total.
pub fn scan(dir: String) -> impl std::future::Future<Output = Reply> + Send + 'static {
    bg(move || {
        let root = FsPath::new(&dir);
        let Ok(md) = std::fs::metadata(root) else { return Reply { value: Value::Null, err: "This folder isn't there any more".into() } };
        let dev = md.dev();
        let mut items: Vec<(String, String, u64, bool)> = vec![];
        let mut loose = 0u64;
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                let p = e.path();
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                let s = size_of(&p, dev);
                if is_dir {
                    items.push((e.file_name().to_string_lossy().into_owned(), p.to_string_lossy().into_owned(), s, true));
                } else {
                    loose += s;
                }
            }
        }
        items.sort_by(|a, b| b.2.cmp(&a.2));
        remember(&items.iter().map(|x| (x.1.clone(), x.2)).collect::<Vec<_>>());
        if loose > 0 {
            items.push(("Files in this folder".into(), String::new(), loose, false));
        }
        let total: u64 = items.iter().map(|x| x.2).sum();
        let (mut used, mut cap) = (0u64, 0u64);
        let c = std::ffi::CString::new(dir.clone()).unwrap_or_default();
        let mut sv: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut sv) } == 0 {
            cap = sv.f_blocks as u64 * sv.f_frsize as u64;
            used = cap.saturating_sub(sv.f_bfree as u64 * sv.f_frsize as u64);
        }
        Reply {
            value: json!({"dir": dir, "items": items.iter().map(|x| json!({"name": x.0, "path": x.1, "size": x.2, "dir": x.3})).collect::<Vec<_>>(),
                          "total": total, "used": used, "cap": cap, "when": hearth_ui::time::now()}),
            err: String::new(),
        }
    })
}

pub fn update(a: &mut App, m: DuMsg) -> Task<Msg> {
    match m {
        DuMsg::Pick(p) => {
            if a.du_sel.as_deref() == Some(p.as_str()) {
                a.du_sel = None;
                return a.navigate(&format!("{PREFIX}{p}"), "");
            }
            a.du_sel = Some(p);
            Task::none()
        }
        DuMsg::Into(p) => {
            a.du_sel = None;
            a.navigate(&format!("{PREFIX}{p}"), "")
        }
        DuMsg::Again => a.reload(),
        DuMsg::Up => {
            let Some(d) = folder_of(&a.path).map(String::from) else { return Task::none() };
            if d == "/" {
                return Task::none();
            }
            a.navigate(&format!("{PREFIX}{}", model::parent_of(&d)), "")
        }
    }
}

// ------------------------------------------------------------------ the page

const COLOURS: [(f32, f32, f32); 7] = [(0.48, 0.29, 0.14), (0.18, 0.35, 0.48), (0.35, 0.25, 0.48), (0.23, 0.42, 0.29), (0.48, 0.23, 0.23), (0.42, 0.35, 0.16), (0.29, 0.25, 0.22)];

fn colour(i: usize) -> Color {
    let c = COLOURS[i % COLOURS.len()];
    Color::from_rgb(c.0, c.1, c.2)
}

/// Squarified treemap (Bruls, Huizing, van Wijk): sizes (biggest first) into the rectangle.
pub fn squarify(sizes: &[f64], r: Rectangle) -> Vec<Rectangle> {
    let total: f64 = sizes.iter().sum();
    let mut out = vec![Rectangle::default(); sizes.len()];
    if total <= 0.0 || r.width <= 0.0 || r.height <= 0.0 {
        return out;
    }
    let scale = (r.width as f64 * r.height as f64) / total;
    let areas: Vec<f64> = sizes.iter().map(|s| s * scale).collect();
    let mut rect = r;
    let mut i = 0;
    while i < areas.len() {
        let short = rect.width.min(rect.height) as f64;
        let mut row = vec![i];
        let worst = |row: &[usize]| -> f64 {
            let s: f64 = row.iter().map(|&k| areas[k]).sum();
            let (mx, mn) = row.iter().fold((0f64, f64::MAX), |(a, b), &k| (a.max(areas[k]), b.min(areas[k])));
            if s <= 0.0 || mn <= 0.0 {
                return f64::MAX;
            }
            ((short * short * mx) / (s * s)).max((s * s) / (short * short * mn))
        };
        while i + row.len() < areas.len() {
            let mut next = row.clone();
            next.push(i + row.len());
            if worst(&next) > worst(&row) {
                break;
            }
            row = next;
        }
        let s: f64 = row.iter().map(|&k| areas[k]).sum();
        if rect.width >= rect.height {
            // a column on the left
            let w = (s / rect.height as f64) as f32;
            let mut y = rect.y;
            for &k in &row {
                let h = (areas[k] / w as f64) as f32;
                out[k] = Rectangle { x: rect.x, y, width: w, height: h };
                y += h;
            }
            rect = Rectangle { x: rect.x + w, width: (rect.width - w).max(0.0), ..rect };
        } else {
            let h = (s / rect.width as f64) as f32;
            let mut x = rect.x;
            for &k in &row {
                let w = (areas[k] / h as f64) as f32;
                out[k] = Rectangle { x, y: rect.y, width: w, height: h };
                x += w;
            }
            rect = Rectangle { y: rect.y + h, height: (rect.height - h).max(0.0), ..rect };
        }
        i += row.len();
    }
    out
}

struct Map_ {
    items: Vec<(String, String, u64)>,
    bg: Color,
}

impl canvas::Program<Msg> for Map_ {
    type State = ();
    fn update(&self, _s: &mut (), event: &canvas::Event, b: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Msg>> {
        if let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            let pt = cursor.position_in(b)?;
            let rects = squarify(&self.items.iter().map(|x| x.2 as f64).collect::<Vec<_>>(), Rectangle::new(Point::ORIGIN, b.size()));
            let i = rects.iter().position(|r| r.contains(pt))?;
            let p = self.items[i].1.clone();
            if !p.is_empty() {
                return Some(canvas::Action::publish(Msg::Du(DuMsg::Into(p))).and_capture());
            }
        }
        None
    }
    fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let rects = squarify(&self.items.iter().map(|x| x.2 as f64).collect::<Vec<_>>(), Rectangle::new(Point::ORIGIN, b.size()));
        for (i, r) in rects.iter().enumerate() {
            if r.width < 1.0 || r.height < 1.0 {
                continue;
            }
            f.fill_rectangle(Point::new(r.x, r.y), Size::new(r.width, r.height), colour(i));
            f.stroke(&Path::rectangle(Point::new(r.x, r.y), Size::new(r.width, r.height)), canvas::Stroke::default().with_color(self.bg).with_width(2.0));
            if r.width > 70.0 && r.height > 36.0 {
                f.fill_text(Text { content: self.items[i].0.clone(), position: Point::new(r.x + 8.0, r.y + 8.0), color: Color::WHITE, size: 13.0.into(), ..Default::default() });
                f.fill_text(Text { content: model::fmt_size(self.items[i].2), position: Point::new(r.x + 8.0, r.y + 25.0), color: Color { a: 0.8, ..Color::WHITE }, size: 11.5.into(), ..Default::default() });
            }
        }
        vec![f.into_geometry()]
    }
    fn mouse_interaction(&self, _s: &(), b: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(b) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

fn ago(when: i64) -> String {
    let s = (hearth_ui::time::now() - when).max(0);
    match s {
        0..=59 => "looked just now".into(),
        60..=3599 => format!("looked {} min ago", s / 60),
        _ => format!("looked {} h ago", s / 3600),
    }
}

/// The disk usage page (board 6): the folders biggest first with bars, beside the treemap.
pub fn page(a: &App) -> El<'_> {
    let p = a.p;
    let v = &a.du;
    if v.is_null() {
        return container(t1("Adding up what's in this folder…", 14.0, p.muted)).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    let items: Vec<(String, String, u64)> = v.get("items").and_then(Value::as_array).map(|l| l.iter().map(|x| (x["name"].as_str().unwrap_or("").to_string(), x["path"].as_str().unwrap_or("").to_string(), x["size"].as_u64().unwrap_or(0))).collect()).unwrap_or_default();
    let biggest = items.first().map(|x| x.2).unwrap_or(1).max(1);
    let mut list = Column::new().spacing(2.0).push(row![t1("Folder", 12.5, p.text).width(Length::FillPortion(5)), t1("Size ▾", 12.5, p.muted).width(Length::FillPortion(2)), Space::new().width(Length::FillPortion(3))]);
    for (i, (n, path, s)) in items.iter().enumerate() {
        let bar = container(container(Space::new().height(Length::Fixed(8.0))).width(Length::FillPortion((*s as f64 / biggest as f64 * 1000.0).max(1.0) as u16)).style(hearth_ui::ui::boxed(colour(i), 4.0, None)));
        let rest = Space::new().width(Length::FillPortion((1000.0 - *s as f64 / biggest as f64 * 1000.0).max(0.0) as u16));
        let r = row![
            row![container(Space::new().width(Length::Fixed(14.0)).height(Length::Fixed(14.0))).style(hearth_ui::ui::boxed(colour(i), 3.0, None)), t1(n.clone(), 13.5, p.text)].spacing(8.0).align_y(iced::Center).width(Length::FillPortion(5)),
            t1(model::fmt_size(*s), 13.5, p.muted).width(Length::FillPortion(2)),
            row![bar, rest].width(Length::FillPortion(3)),
        ]
        .align_y(iced::Center)
        .padding([6.0, 8.0]);
        let lit = a.du_sel.as_deref() == Some(path.as_str()) && !path.is_empty();
        let r = container(r).style(hearth_ui::ui::boxed(if lit { hearth_ui::Pal::a(p.accent, 0.18) } else { Color::TRANSPARENT }, 6.0, if lit { Some((p.accent, 1.0)) } else { None }));
        let el: El = if path.is_empty() { r.into() } else { iced::widget::mouse_area(r).on_press(Msg::Du(DuMsg::Pick(path.clone()))).interaction(mouse::Interaction::Pointer).into() };
        list = list.push(el);
    }
    let map = canvas::Canvas::new(Map_ { items: items.clone(), bg: p.bg }).width(Length::Fill).height(Length::Fill);
    let left = container(iced::widget::scrollable(list)).width(Length::Fixed(560.0)).height(Length::Fill);
    let right = container(map).width(Length::Fill).height(Length::Fill).clip(true).style(hearth_ui::ui::boxed(p.bg, p.r(10.0), Some((p.line, 1.0))));
    column![row![left, right].spacing(16.0).padding([12.0, 18.0]).height(Length::Fill)].into()
}

/// The commands bar on the page: Look again, Up a level, Move to Trash, and used of total · when.
pub fn bar_line(a: &App) -> String {
    let v = &a.du;
    let (used, cap) = (v.get("used").and_then(Value::as_u64).unwrap_or(0), v.get("cap").and_then(Value::as_u64).unwrap_or(0));
    if cap == 0 {
        return String::new();
    }
    format!("{} used of {} · {}", model::fmt_space(used), model::fmt_space(cap), ago(v.get("when").and_then(Value::as_i64).unwrap_or(0)))
}

pub fn status_line(a: &App) -> String {
    let v = &a.du;
    let n = v.get("items").and_then(Value::as_array).map(|l| l.iter().filter(|x| x["dir"].as_bool() == Some(true)).count()).unwrap_or(0);
    format!("{} · {}", model::plural(n, "folder", "folders"), model::fmt_size(v.get("total").and_then(Value::as_u64).unwrap_or(0)))
}

pub fn title(p: &str) -> String {
    format!("Disk usage: {}", base(folder_of(p).unwrap_or(p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn squarify_fills_the_box() {
        let r = squarify(&[6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0], Rectangle::new(Point::ORIGIN, Size::new(600.0, 400.0)));
        let area: f32 = r.iter().map(|x| x.width * x.height).sum();
        assert!((area - 240_000.0).abs() < 50.0, "{area}");
        assert!(r.iter().all(|x| x.x >= -0.01 && x.y >= -0.01 && x.x + x.width <= 600.5 && x.y + x.height <= 400.5));
    }
}
