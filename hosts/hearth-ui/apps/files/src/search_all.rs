//! Search every drive at once (docs/mockups/checklists/files-rustyfiles.md, board 4; rustyfiles' name index, made
//! Hearth's): the name index Hearth already keeps (hearth-search, like Baloo: names only, built in the background at
//! the lowest priority, inotify following changes) answers as you type, for every drive it covers. "Search in" picks
//! this folder and below (Files' own search, as before) or every drive; Kind, Date modified and Size narrow what's
//! found, "Look inside files" asks the index for text inside documents too. Settings › Search (here, a dialog):
//! the index on or off, the drives it covers, what's left out, written through hearth-search prefs-set (its file is
//! kept the safe way: atomic, .bak, merge-on-write, red flag 9). Nothing here runs unless you search.

use crate::app::{App, Msg, Overlay};
use crate::backend::{self, Reply};
use crate::model::{self, Entry};
use hearth_ui::ui::{self, btn, t, t1, tb, ts, Kind};
use hearth_ui::Pal;
use iced::widget::{column, container, row, Column, Space};
use iced::{Color, Element, Length, Task};
use serde_json::{json, Value};
use std::time::Instant;

type El<'a> = Element<'a, Msg>;

pub const KINDS: [&str; 6] = ["Any kind", "Documents", "Pictures", "Videos", "Music", "Folders"];
pub const DATES: [&str; 5] = ["Any date", "Today", "This week", "This month", "This year"];
pub const SIZES: [&str; 4] = ["Any size", "Small (under 1 MB)", "Medium (1 to 100 MB)", "Large (over 100 MB)"];

/// What's chosen for searching (this window only; never saved: it's a search, not a setting).
#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub every_drive: bool,
    pub kind: usize,
    pub date: usize,
    pub size: usize,
    pub inside: bool,
    /// "1,204,113 names · answered in 0.04 s"
    pub meta: String,
    /// hearth-search status (for the status bar and Settings › Search).
    pub status: Value,
}

#[derive(Debug, Clone)]
pub enum SaMsg {
    Where,
    Kind,
    Date,
    Size,
    Inside,
    Answer(String, f64, Reply),
    Status(Reply),
    Settings,
    SetIndex(bool),
    Drive(String, bool),
    Leave(String, bool),
    Close,
}

fn helper() -> String {
    hearth_ui::run::shell_helper("hearth-search")
}

fn call(args: &[&str], input: Option<String>) -> impl std::future::Future<Output = Reply> + Send + 'static {
    let mut cmd = vec!["python3".to_string(), helper()];
    cmd.extend(args.iter().map(|s| s.to_string()));
    backend::call_cmd(cmd, 20, input)
}

/// hearth-search status, for the status bar line and the settings.
pub fn load_status() -> Task<Msg> {
    Task::perform(call(&["status"], None), |r| Msg::SAll(SaMsg::Status(r)))
}

/// Search every drive: the index's answer for these words.
pub fn ask(a: &mut App, q: &str) -> Task<Msg> {
    let q = q.to_string();
    let mut args = vec!["query", "--limit", "5000"];
    if a.sfilt.inside {
        args.push("--contents");
    }
    args.push(q.as_str());
    let started = Instant::now();
    let qq = q.clone();
    let st = if a.sfilt.status.is_null() { load_status() } else { Task::none() };
    Task::batch([st, Task::perform(call(&args, None), move |r| Msg::SAll(SaMsg::Answer(qq.clone(), started.elapsed().as_secs_f64(), r)))])
}

/// Does a found item pass Kind, Date modified and Size?
pub fn passes(f: &Filters, e: &Entry) -> bool {
    let k = model::kind_name(e).to_lowercase();
    let low = e.name.to_lowercase();
    let ext = low.rsplit_once('.').map(|x| x.1).unwrap_or("");
    let kind_ok = match f.kind {
        1 => !e.dir && (["pdf", "doc", "docx", "odt", "txt", "md", "rtf", "ods", "xls", "xlsx", "odp", "ppt", "pptx", "csv"].contains(&ext) || k.contains("document")),
        2 => !e.dir && (["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "heic", "avif", "tif", "tiff"].contains(&ext) || k.contains("picture")),
        3 => !e.dir && (["mp4", "mkv", "webm", "mov", "avi", "m4v"].contains(&ext) || k.contains("video")),
        4 => !e.dir && (["mp3", "flac", "ogg", "wav", "opus", "m4a", "aac"].contains(&ext) || k.contains("sound") || k.contains("audio")),
        5 => e.dir,
        _ => true,
    };
    let now = hearth_ui::time::now();
    let age = now - e.mtime;
    let date_ok = match f.date {
        1 => age < 86_400,
        2 => age < 7 * 86_400,
        3 => age < 31 * 86_400,
        4 => age < 366 * 86_400,
        _ => true,
    };
    let size_ok = match f.size {
        1 => !e.dir && e.size < 1_000_000,
        2 => !e.dir && (1_000_000..=100_000_000).contains(&e.size),
        3 => !e.dir && e.size > 100_000_000,
        _ => true,
    };
    kind_ok && date_ok && size_ok
}

fn entry_of(h: &Value, home: &str) -> Entry {
    let path = h.get("path").and_then(Value::as_str).unwrap_or("").to_string();
    let name = h.get("name").and_then(Value::as_str).map(String::from).unwrap_or_else(|| model::base(&path));
    let md = std::fs::symlink_metadata(&path).ok();
    let dir = h.get("dir").and_then(Value::as_bool).unwrap_or_else(|| md.as_ref().map(|m| m.is_dir()).unwrap_or(false));
    let size = if dir { 0 } else { md.as_ref().map(|m| m.len()).unwrap_or(0) };
    let mtime = md.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).or_else(|| h.get("when").and_then(Value::as_i64)).unwrap_or(0);
    let folder = model::parent_of(&path);
    let where_ = if folder.starts_with(home) { folder.replacen(home, "~", 1) } else { folder };
    Entry { name, path, dir, size, mtime, where_, ..Default::default() }
}

fn plural_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} million", n as f64 / 1e6)
    } else {
        let s = n.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        out
    }
}

/// The status bar's line while searching every drive: what the index covers and how it's doing.
pub fn index_line(a: &App) -> String {
    let st = &a.sfilt.status;
    if st.is_null() {
        return String::new();
    }
    if st.get("prefs").and_then(|p| p.get("indexing")).and_then(Value::as_bool) == Some(false) {
        return "The name index is off (Settings › Search)".into();
    }
    let roots: Vec<String> = st.get("roots").and_then(Value::as_array).map(|r| r.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let how = if st.get("running").and_then(Value::as_bool) == Some(true) && st.get("complete").and_then(Value::as_bool) != Some(true) {
        "still building"
    } else if let Some(p) = st.get("paused").and_then(Value::as_str).filter(|p| !p.is_empty()) {
        if p == "battery" { "paused on battery" } else { "paused" }
    } else {
        "up to date"
    };
    format!("Name index: {} · {how}", if roots.is_empty() { "Home".into() } else { roots.join(", ") })
}

pub fn update(a: &mut App, m: SaMsg) -> Task<Msg> {
    match m {
        SaMsg::Where => {
            a.sfilt.every_drive = !a.sfilt.every_drive;
            return redo(a);
        }
        SaMsg::Kind => a.sfilt.kind = (a.sfilt.kind + 1) % KINDS.len(),
        SaMsg::Date => a.sfilt.date = (a.sfilt.date + 1) % DATES.len(),
        SaMsg::Size => a.sfilt.size = (a.sfilt.size + 1) % SIZES.len(),
        SaMsg::Inside => {
            a.sfilt.inside = !a.sfilt.inside;
            return redo(a);
        }
        SaMsg::Answer(q, secs, r) => {
            if a.found_query != q || !a.sfilt.every_drive {
                return Task::none();
            }
            a.search = None;
            if !r.ok() {
                return a.say(&r.err, true);
            }
            let Some(list) = r.value.as_array() else {
                a.found = Some(vec![]);
                a.rebuild();
                return a.say("The name index isn't ready yet: Settings › Search builds it", false);
            };
            let home = a.home.clone();
            a.found = Some(list.iter().map(|h| entry_of(h, &home)).collect());
            let names = a.sfilt.status.get("files").and_then(Value::as_u64).unwrap_or(0);
            a.sfilt.meta = if names > 0 { format!("{} names · answered in {:.2} s", plural_count(names), secs) } else { format!("answered in {secs:.2} s") };
            a.rebuild();
            return Task::none();
        }
        SaMsg::Status(r) => {
            if r.ok() {
                a.sfilt.status = r.value;
            }
        }
        SaMsg::Settings => {
            a.overlay = Some(Overlay::SearchSet);
            return load_status();
        }
        SaMsg::SetIndex(on) => return set(json!({"indexing": on})),
        SaMsg::Drive(path, on) => {
            let mut folders: Vec<String> = folders(a);
            folders.retain(|f| *f != path);
            if on {
                folders.push(path);
            }
            return set(json!({"folders": folders}));
        }
        SaMsg::Leave(path, on) => {
            let mut ex: Vec<String> = a.sfilt.status.get("prefs").and_then(|p| p.get("exclude")).and_then(Value::as_array).map(|x| x.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
            ex.retain(|f| *f != path);
            if on {
                ex.push(path);
            }
            return set(json!({"exclude": ex}));
        }
        SaMsg::Close => a.overlay = None,
    }
    a.rebuild();
    Task::none()
}

/// The folders the index covers (its prefs; Home when none were chosen).
fn folders(a: &App) -> Vec<String> {
    a.sfilt.status.get("prefs").and_then(|p| p.get("folders")).and_then(Value::as_array).map(|x| x.iter().filter_map(|v| v.as_str().map(String::from)).collect()).filter(|v: &Vec<String>| !v.is_empty()).unwrap_or_else(|| vec!["~".into()])
}

fn set(v: Value) -> Task<Msg> {
    Task::perform(call(&["prefs-set"], Some(v.to_string())), |_| Msg::SAll(SaMsg::Status(Reply { value: Value::Null, err: "again".into() }))).chain(load_status())
}

/// The search again with what was just chosen (where, or looking inside files).
fn redo(a: &mut App) -> Task<Msg> {
    if a.found.is_some() && !a.found_query.is_empty() {
        a.search_text = a.found_query.clone();
        return crate::app::update(a, Msg::SearchGo);
    }
    a.rebuild();
    Task::none()
}

fn chip<'a>(p: &Pal, label: String, on: bool, m: Msg) -> El<'a> {
    let (bg, fg, line) = if on { (Pal::a(p.accent, 0.18), p.text, Pal::a(p.accent, 0.5)) } else { (Color::TRANSPARENT, p.muted, p.line) };
    iced::widget::button(t1(label, 13.0, fg)).on_press(m).padding([5.0, 12.0]).style(move |_, _| iced::widget::button::Style { background: Some(bg.into()), text_color: fg, border: iced::Border { radius: 14.0.into(), width: 1.0, color: line }, ..Default::default() }).into()
}

/// The search's bar (replacing the commands while there are results): where, Kind, Date modified, Size, Look inside
/// files, and how many names answered how fast.
pub fn bar(a: &App) -> El<'_> {
    let p = a.p;
    let f = &a.sfilt;
    let s = |m: SaMsg| Msg::SAll(m);
    let mut r = row![
        chip(&p, format!("Search in: {} ▾", if f.every_drive { "Every drive" } else { "This folder and below" }), true, s(SaMsg::Where)),
        chip(&p, format!("{} ▾", if f.kind == 0 { "Kind".to_string() } else { format!("Kind: {}", KINDS[f.kind]) }), f.kind > 0, s(SaMsg::Kind)),
        chip(&p, format!("{} ▾", if f.date == 0 { "Date modified".to_string() } else { DATES[f.date].to_string() }), f.date > 0, s(SaMsg::Date)),
        chip(&p, format!("{} ▾", if f.size == 0 { "Size".to_string() } else { SIZES[f.size].to_string() }), f.size > 0, s(SaMsg::Size)),
        chip(&p, format!("{} Look inside files", if f.inside { "☑" } else { "☐" }), f.inside, s(SaMsg::Inside)),
    ]
    .spacing(8.0)
    .align_y(iced::Center);
    r = r.push(Space::new().width(Length::Fill));
    if f.every_drive && !f.meta.is_empty() {
        r = r.push(t1(f.meta.clone(), 13.0, p.muted));
    }
    r = r.push(iced::widget::button(t1("Search settings", 13.0, p.accent)).on_press(s(SaMsg::Settings)).style(|_, _| iced::widget::button::Style { background: None, ..Default::default() }));
    container(r).padding([7.0, 14.0]).width(Length::Fill).into()
}

fn tile<'a>(p: &Pal, title: &str, sub: String, right: El<'a>) -> El<'a> {
    container(row![column![tb(title.to_string(), 14.5, p.text), t(sub, 13.0, p.muted)].spacing(3.0).width(Length::Fill), right].spacing(14.0).align_y(iced::Center))
        .padding(14.0)
        .width(Length::Fill)
        .style(ui::boxed(Color::TRANSPARENT, p.r(12.0), Some((p.line, 1.0))))
        .into()
}

pub fn switch<'a>(p: &Pal, on: bool, m: Msg) -> El<'a> {
    let (bg, knob) = (if on { p.accent } else { Pal::mix(p.panel, p.line, 0.8) }, Color::from_rgb(0.95, 0.92, 0.88));
    let dot = container(Space::new().width(Length::Fixed(18.0)).height(Length::Fixed(18.0))).style(ui::boxed(knob, 9.0, None));
    let inner = if on { row![Space::new().width(Length::Fill), dot] } else { row![dot, Space::new().width(Length::Fill)] };
    iced::widget::button(container(inner).padding(3.0).width(Length::Fixed(42.0)).style(ui::boxed(bg, 12.0, None))).on_press(m).padding(0.0).style(|_, _| iced::widget::button::Style { background: None, ..Default::default() }).into()
}

/// Settings › Search (board 4): the index on or off, the drives it covers, what's left out.
pub fn dialog(a: &App) -> El<'_> {
    let p = a.p;
    let s = |m: SaMsg| Msg::SAll(m);
    let st = &a.sfilt.status;
    let on = st.get("prefs").and_then(|x| x.get("indexing")).and_then(Value::as_bool).unwrap_or(true);
    let have = folders(a);
    let home = a.home.clone();
    let covers = |path: &str| -> bool { have.iter().any(|f| { let f = if f == "~" { home.clone() } else { f.replacen('~', &home, 1) }; f == path }) };
    // the drives Files lists under This PC (with a place to be in), and Home
    let mut drives: Vec<(String, String)> = vec![("Home".into(), a.home.clone())];
    for q in &a.raw_places {
        let (path, label) = (q.get("path").and_then(Value::as_str).unwrap_or(""), q.get("label").and_then(Value::as_str).unwrap_or(""));
        if q.get("section").and_then(Value::as_str) == Some("drives") && !path.is_empty() && path != "/" && !label.is_empty() {
            drives.push((label.to_string(), path.to_string()));
        }
    }
    let mut dl = Column::new().spacing(6.0);
    for (label, path) in &drives {
        let c = covers(path);
        dl = dl.push(row![t1(label.clone(), 13.5, p.text).width(Length::Fill), switch(&p, c, s(SaMsg::Drive(if *path == a.home { "~".into() } else { path.clone() }, !c)))].align_y(iced::Center));
    }
    let ex: Vec<String> = st.get("prefs").and_then(|x| x.get("exclude")).and_then(Value::as_array).map(|x| x.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
    let mut el = Column::new().spacing(6.0).push(t("Hidden folders, caches, the Trash, game libraries and build folders are never read.", 13.0, p.muted));
    for e in &ex {
        el = el.push(row![t1(e.clone(), 13.5, p.text).width(Length::Fill), btn(&p, "Read it again", Kind::Normal, false, Some(s(SaMsg::Leave(e.clone(), false))))].align_y(iced::Center));
    }
    if !a.path.starts_with('/') || ex.iter().any(|e| *e == a.path) {
    } else {
        el = el.push(btn(&p, format!("Leave out “{}”", model::base(&a.path)), Kind::Normal, false, Some(s(SaMsg::Leave(a.path.clone(), true)))));
    }
    let names = st.get("files").and_then(Value::as_u64).unwrap_or(0);
    let col = column![
        ts("Settings › Search", 19.0, p.text),
        tile(&p, "Keep a name index of your drives", format!("Only names and folders, never what's in the files (unless you search inside them). Built in the background, quietly.{}", if names > 0 { format!(" {} names now.", plural_count(names)) } else { String::new() }), switch(&p, on, s(SaMsg::SetIndex(!on)))),
        tile(&p, "Drives it covers", "Searching every drive looks in these".into(), dl.width(Length::Fixed(260.0)).into()),
        tile(&p, "Left out", String::new(), el.width(Length::Fixed(360.0)).into()),
        row![Space::new().width(Length::Fill), btn(&p, "Close", Kind::Primary, false, Some(s(SaMsg::Close)))],
    ]
    .spacing(10.0);
    ui::dialog_box(&p, 680.0, col)
}
