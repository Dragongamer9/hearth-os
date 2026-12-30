mod protocol;

// Compile the actual Files modules, rather than maintaining a second lookalike.
// Keep these aliases at crate root because the Files modules refer to one another.
#[allow(dead_code)]
#[path = "../../files/src/kind.rs"]
mod kind;
#[allow(dead_code)]
#[path = "../../files/src/model.rs"]
mod model;
#[allow(dead_code, unused_mut)]
#[path = "../../files/src/thumbs.rs"]
mod thumbs;
#[allow(dead_code)]
#[path = "../../files/src/ui.rs"]
mod ui;
// Files' optional context-menu payload is opaque to its renderer. The picker
// never constructs a Files context menu (or exposes file mutation operations).
pub enum MenuCmd {}

use std::{collections::{BTreeSet, HashMap}, ffi::CString, fs, io::Write, os::unix::ffi::OsStrExt, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};
use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Ctx, Fonts, KeyEvent, Keysym, Pointer, Symbol, Weight};
use smithay_client_toolkit::reexports::calloop::channel;
use tiny_skia::Pixmap;
use lumen_app::Editor;
use model::{Entry, SortBy};
use protocol::{Request, Response};
use ui::{Hit, SideItem, ViewMode};

const FOOTER_H: f32 = 64.0;
const TILE: f32 = 112.0;

struct Picker {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    request: Request,
    folder: PathBuf,
    entries: Vec<Entry>,
    selected: BTreeSet<usize>,
    focus: Option<usize>,
    anchor: Option<usize>,
    scroll: f32,
    hidden: bool,
    location: Option<Editor>,
    search: Option<Editor>,
    query: String,
    error: String,
    last_click: Option<(usize, Instant)>,
    mime_globs: Vec<(String, String, bool)>,
    mode: ViewMode,
    sort: SortBy,
    side: Vec<SideItem>,
    hover: Option<Hit>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    thumbnailer: Option<thumbs::Thumbnailer>,
    thumbnails: HashMap<thumbs::Job, Option<Pixmap>>,
    pending: Vec<thumbs::Job>,
    /// The file name field of a save dialog.
    name: Option<Editor>,
    suggested: String,
    /// The exact on-disk name behind a lossy `name`, while it is unedited.
    raw_name: Option<std::ffi::OsString>,
    /// A destination the user has been warned already exists.
    confirm: Option<PathBuf>,
    /// The toolbar editor is naming a new folder, not navigating.
    creating: bool,
}

fn glob(pattern: &str, name: &[u8], case_sensitive: bool) -> bool {
    let (Ok(pattern), Ok(name)) = (CString::new(pattern), CString::new(name)) else { return false };
    // POSIX fnmatch handles shell globs, including Chromium's *.[pP][nN][gG].
    unsafe { libc::fnmatch(pattern.as_ptr(), name.as_ptr(), if case_sensitive { 0 } else { libc::FNM_CASEFOLD }) == 0 }
}

fn sidebar() -> Vec<SideItem> {
    let mut side = vec![SideItem { label: "Home".into(), path: model::home(), symbol: Symbol::Folder, section: Some("Quick access") }];
    for (label, path) in model::user_dirs() {
        let symbol = match label.as_str() {
            "Desktop" => Symbol::Monitor, "Documents" => Symbol::Document,
            "Downloads" => Symbol::ArrowDown, "Pictures" => Symbol::Image,
            "Music" => Symbol::Music, "Videos" => Symbol::Play, _ => Symbol::Folder,
        };
        side.push(SideItem { label, path, symbol, section: None });
    }
    side.push(SideItem { label: "File System".into(), path: "/".into(), symbol: Symbol::Monitor, section: Some("Devices") });
    for (label, path) in model::drives() {
        side.push(SideItem { label, path, symbol: Symbol::Folder, section: None });
    }
    side
}

impl Picker {
    fn new(mut request: Request) -> Self {
        let suggested = PathBuf::from(std::ffi::OsStr::from_bytes(&request.folder));
        let folder = if suggested.is_absolute() && suggested.is_dir() { suggested } else {
            let downloads = model::user_dirs().into_iter().find(|(label, _)| label == "Downloads").map(|(_, path)| path);
            request.save.then_some(downloads).flatten().filter(|p| p.is_dir())
                .or_else(|| std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_dir()))
                .unwrap_or_else(|| PathBuf::from("/"))
        };
        if request.filter >= request.filters.len() { request.filter = 0; }
        let mime_globs = fs::read_to_string("/usr/share/mime/globs2").unwrap_or_default().lines()
            .filter(|l| !l.starts_with('#')).filter_map(|line| {
                let mut fields = line.split(':'); fields.next()?;
                Some((fields.next()?.to_owned(), fields.next()?.to_owned(), fields.next().is_some_and(|f| f.contains("cs"))))
            }).collect();
        let suggested = String::from_utf8_lossy(&request.name).into_owned();
        let name = (request.save && !request.directory).then(|| Editor::stem_selected(suggested.clone()));
        let raw_name = Some(std::ffi::OsStr::from_bytes(&request.name).to_owned());
        let mut picker = Self {
            palette: AppPalette::load(), fonts: lumen_app::fonts(), request, folder,
            entries: Vec::new(), selected: BTreeSet::new(), focus: None, anchor: None,
            scroll: 0.0, hidden: false, location: None, search: None, query: String::new(),
            error: String::new(), last_click: None, mime_globs, mode: ViewMode::Grid,
            sort: SortBy::Name, side: sidebar(), hover: None, back: Vec::new(), forward: Vec::new(),
            thumbnailer: None, thumbnails: HashMap::new(), pending: Vec::new(),
            name, suggested, raw_name, confirm: None, creating: false,
        };
        picker.reload(false);
        picker
    }

    fn matches(&self, path: &Path) -> bool {
        let Some((_, rules)) = self.request.filters.get(self.request.filter) else { return true };
        let name = path.file_name().unwrap_or_default().as_bytes();
        rules.is_empty() || rules.iter().any(|(kind, value)| match kind {
            0 => glob(value, name, true),
            1 if value == "application/octet-stream" => true,
            1 => self.mime_globs.iter().any(|(mime, pattern, cs)| {
                (mime == value || value.strip_suffix("/*").is_some_and(|prefix| mime.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/')))) && glob(pattern, name, *cs)
            }),
            _ => false,
        })
    }

    fn read_entries(&self, folder: &Path) -> std::io::Result<Vec<Entry>> {
        Ok(model::list(folder, self.hidden, self.sort)?.into_iter().filter(|e| {
            (e.is_dir || (!self.request.directory && e.path.is_file() && self.matches(&e.path)))
                && (self.query.is_empty() || e.name.to_lowercase().contains(&self.query.to_lowercase()))
        }).collect())
    }

    fn reload(&mut self, preserve: bool) {
        match self.read_entries(&self.folder) {
            Ok(entries) => self.replace_entries(entries, preserve),
            Err(e) => self.error = e.to_string(),
        }
    }

    fn replace_entries(&mut self, entries: Vec<Entry>, preserve: bool) {
        let selected: BTreeSet<PathBuf> = self.selected.iter().filter_map(|i| self.entries.get(*i)).map(|e| e.path.clone()).collect();
        let focused = self.focus.and_then(|i| self.entries.get(i)).map(|e| e.path.clone());
        let anchor = self.anchor.and_then(|i| self.entries.get(i)).map(|e| e.path.clone());
        self.entries = entries;
        self.selected = self.entries.iter().enumerate().filter(|(_, e)| preserve && selected.contains(&e.path)).map(|(i, _)| i).collect();
        self.focus = self.entries.iter().position(|e| preserve && Some(&e.path) == focused.as_ref());
        self.anchor = self.entries.iter().position(|e| preserve && Some(&e.path) == anchor.as_ref());
        if !preserve { self.scroll = 0.0; }
        self.last_click = None;
        self.hover = None;
        self.error.clear();
        self.pending.clear();
        self.confirm = None;
        self.thumbnails.retain(|job, _| job.path.parent() == Some(self.folder.as_path()));
    }

    fn navigate(&mut self, path: PathBuf, history: bool) -> bool {
        // Resolve and read before changing state: failures leave selection and
        // location text intact so the user can correct the path.
        let path = match fs::canonicalize(&path) {
            Ok(path) if path.is_dir() => path,
            _ => { self.error = "That folder is unavailable".into(); return false; }
        };
        let old_query = std::mem::take(&mut self.query);
        let entries = match self.read_entries(&path) {
            Ok(entries) => entries,
            Err(e) => { self.query = old_query; self.error = e.to_string(); return false; }
        };
        if history && path != self.folder { self.back.push(self.folder.clone()); self.forward.clear(); }
        self.folder = path;
        self.location = None;
        self.search = None;
        self.replace_entries(entries, false);
        true
    }

    fn history(&mut self, forward: bool) {
        let path = if forward { self.forward.last() } else { self.back.last() }.cloned();
        if let Some(path) = path {
            let old = self.folder.clone();
            if self.navigate(path, false) {
                if forward { self.forward.pop(); self.back.push(old); }
                else { self.back.pop(); self.forward.push(old); }
            }
        }
    }

    fn begin_location(&mut self) {
        self.search = None;
        self.creating = false;
        self.location = Some(Editor::new(self.folder.to_string_lossy().into_owned()));
    }

    fn begin_new_folder(&mut self) {
        self.search = None;
        self.creating = true;
        self.location = Some(Editor::new("New folder".into()));
    }

    fn create_folder(&mut self) {
        let Some(editor) = &self.location else { return };
        let name = editor.text.trim();
        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            self.error = "Enter a folder name without slashes".into();
            return;
        }
        let path = self.folder.join(name);
        match fs::create_dir(&path) {
            Ok(()) => { self.navigate(path, true); }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => self.error = "That name is already taken".into(),
            Err(e) => self.error = e.to_string(),
        }
    }

    fn submit_location(&mut self) {
        if self.creating { return self.create_folder(); }
        let Some(editor) = &self.location else { return };
        // An untouched non-UTF-8 current path must not round-trip through its
        // lossy display string. Actual entry and response paths remain bytes.
        let text = &editor.text;
        let path = if text == &self.folder.to_string_lossy() { self.folder.clone() }
            else if text == "~" { model::home() }
            else if let Some(rest) = text.strip_prefix("~/") { model::home().join(rest) }
            else { self.folder.join(text) };
        self.navigate(path, true);
    }

    fn view(&self, width: f32, height: f32) -> ui::View<'_> {
        ui::View {
            width, height: height - FOOTER_H, palette: &self.palette, fonts: &self.fonts,
            cwd: &self.folder, entries: &self.entries, selected: &self.selected,
            mode: self.mode, tile: TILE, scroll: self.scroll, sort: self.sort,
            side: &self.side, hover: self.hover.as_ref(), edit: None,
            can_back: !self.back.is_empty(), can_forward: !self.forward.is_empty(),
            file_actions: false, can_paste: false, path_selected: false,
            menu: None, status: "",
        }
    }

    fn hit(&self, x: f32, y: f32, width: f32, height: f32) -> Option<Hit> {
        if x < 0.0 || x >= width || y < 0.0 || y >= height - FOOTER_H - ui::STATUS_H { return None; }
        // Breadcrumbs underneath the location editor must not navigate.
        if self.location.is_some() && (172.0..width - 296.0).contains(&x) && y < ui::TOOLBAR_H { return Some(Hit::PathBar); }
        self.view(width, height).hit(x, y)
    }

    fn clamp_scroll(&mut self, width: f32, height: f32) {
        let view = self.view(width, height);
        self.scroll = self.scroll.clamp(0.0, (view.content_height() - view.content_rect().3).max(0.0));
    }

    fn ensure_visible(&mut self, i: usize, width: f32, height: f32) {
        let view = self.view(width, height);
        let (_, cy, _, ch) = view.content_rect();
        let (_, y, _, h) = view.item_rect(i);
        let top = cy + if self.mode == ViewMode::List { ui::HEADER_H } else { 0.0 };
        if y < top { self.scroll -= top - y + 8.0; }
        else if y + h > cy + ch { self.scroll += y + h - (cy + ch) + 8.0; }
        self.clamp_scroll(width, height);
    }

    fn select(&mut self, i: usize, toggle: bool, extend: bool) {
        if i >= self.entries.len() { return; }
        if extend && self.request.multiple {
            let anchor = self.anchor.or(self.focus).unwrap_or(i);
            if !toggle { self.selected.clear(); }
            self.selected.extend(anchor.min(i)..=anchor.max(i));
            self.anchor = Some(anchor);
        } else {
            if !toggle || !self.request.multiple { self.selected.clear(); }
            if !self.selected.insert(i) { self.selected.remove(&i); }
            self.anchor = Some(i);
        }
        self.focus = Some(i);
        self.error.clear();
    }

    fn move_focus(&mut self, key: Keysym, shift: bool, width: f32, height: f32) {
        if self.entries.is_empty() { return; }
        let cols = if self.mode == ViewMode::Grid { self.view(width, height).columns() } else { 1 };
        let old = self.focus.unwrap_or(0);
        let i = match key {
            Keysym::Left => old.saturating_sub(1),
            Keysym::Right => old + usize::from(self.focus.is_some()),
            Keysym::Up => old.saturating_sub(cols),
            Keysym::Down => old + if self.focus.is_some() { cols } else { 0 },
            Keysym::End => self.entries.len() - 1,
            _ => 0,
        }.min(self.entries.len() - 1);
        if shift && self.request.multiple { self.select(i, false, true); }
        else if !self.request.multiple { self.select(i, false, false); }
        else { self.focus = Some(i); }
        self.ensure_visible(i, width, height);
    }

    fn activate(&mut self, ctx: &mut Ctx<Self>) {
        if let Some(i) = self.focus {
            if self.entries[i].is_dir { self.navigate(self.entries[i].path.clone(), true); return; }
            if self.selected.is_empty() { self.selected.insert(i); }
        }
        self.accept(ctx);
    }

    fn response(&self) -> Result<Response, String> {
        let mut paths: Vec<&Path> = self.selected.iter().filter_map(|i| self.entries.get(*i)).map(|e| e.path.as_path()).collect();
        if paths.is_empty() && self.request.directory { paths.push(&self.folder); }
        if paths.is_empty() { return Err("Select a file first".into()); }
        if !self.request.multiple && paths.len() > 1 { return Err("Select one item".into()); }
        if paths.iter().any(|p| if self.request.directory { !p.is_dir() } else { !p.is_file() || !self.matches(p) }) {
            return Err("Select only the requested type; the selection may have moved".into());
        }
        Ok(Response { paths: paths.iter().map(|p| p.as_os_str().as_bytes().to_vec()).collect(), filter: self.request.filter })
    }

    /// Where the name field points, relative to the open folder. A directory
    /// means the user is navigating rather than naming a file.
    fn save_target(&self) -> Result<PathBuf, String> {
        let text = self.name.as_ref().map_or("", |editor| editor.text.as_str());
        if text.trim().is_empty() { return Err("Enter a file name".into()); }
        let raw = self.raw_name.as_ref().filter(|raw| raw.to_string_lossy() == text);
        let path = if let Some(raw) = raw { self.folder.join(raw) }
            else if text == "~" { model::home() }
            else if let Some(rest) = text.strip_prefix("~/") { model::home().join(rest) }
            else { self.folder.join(text) };
        if path.is_dir() { return Ok(path); }
        if text.ends_with('/') { return Err("That folder is unavailable".into()); }
        let parent = path.parent().filter(|parent| parent.is_dir()).ok_or("That folder is unavailable")?;
        let parent = CString::new(parent.as_os_str().as_bytes()).map_err(|_| "That name isn't valid")?;
        if unsafe { libc::access(parent.as_ptr(), libc::W_OK) } != 0 { return Err("You can't save in this folder".into()); }
        Ok(path)
    }

    fn name_edited(&mut self) {
        self.raw_name = None;
        self.confirm = None;
        self.selected.clear();
        self.focus = None;
        self.anchor = None;
        self.error.clear();
    }

    /// Picking an existing file offers its name; folders leave the name alone.
    fn sync_name(&mut self) {
        if self.name.is_none() { return; }
        self.confirm = None;
        let Some(entry) = self.selected.first().and_then(|i| self.entries.get(*i)).filter(|e| !e.is_dir) else { return };
        self.raw_name = entry.path.file_name().map(ToOwned::to_owned);
        self.name = Some(Editor::stem_selected(entry.name.clone()));
    }

    /// Decides what accepting does: navigates, asks to confirm, or answers.
    fn resolve_save(&mut self) -> Option<Response> {
        if let Some(entry) = self.selected.first().and_then(|i| self.entries.get(*i)).filter(|e| e.is_dir) {
            self.navigate(entry.path.clone(), true);
            return None;
        }
        let path = match self.save_target() { Ok(path) => path, Err(e) => { self.error = e; return None; } };
        if path.is_dir() {
            if self.navigate(path, true) { self.name = Some(Editor::stem_selected(self.suggested.clone())); self.raw_name = None; }
            return None;
        }
        // lstat, so a dangling symlink is also confirmed rather than replaced.
        if fs::symlink_metadata(&path).is_ok() && self.confirm.as_ref() != Some(&path) {
            self.error = format!("\"{}\" already exists. Replace it?", path.file_name().unwrap_or_default().to_string_lossy());
            self.confirm = Some(path);
            return None;
        }
        Some(Response { paths: vec![path.as_os_str().as_bytes().to_vec()], filter: self.request.filter })
    }

    fn respond(&mut self, response: Response, ctx: &mut Ctx<Self>) {
        let mut out = std::io::stdout().lock();
        if serde_json::to_writer(&mut out, &response).is_ok() && out.flush().is_ok() { ctx.close(); }
        else { self.error = "Could not return the selection".into(); }
    }

    fn accept(&mut self, ctx: &mut Ctx<Self>) {
        if self.name.is_some() {
            if let Some(response) = self.resolve_save() { self.respond(response, ctx); }
            return;
        }
        if !self.request.directory && self.selected.len() == 1 {
            let entry = &self.entries[*self.selected.first().unwrap()];
            if entry.is_dir { self.navigate(entry.path.clone(), true); return; }
        }
        let response = match self.response() { Ok(r) => r, Err(e) => { self.error = e; return; } };
        self.respond(response, ctx);
    }

    /// (name x, name width, filter x, filter width); name width 0 when absent.
    fn footer_fields(&self, width: f32) -> (f32, f32, f32, f32) {
        if self.name.is_none() { return (16.0, 0.0, 16.0, (width - 300.0).min(340.0)); }
        let filter = if self.request.filters.len() > 1 { ((width - 288.0) * 0.4).min(220.0) } else { 0.0 };
        let name = width - 280.0 - if filter > 0.0 { filter + 8.0 } else { 0.0 };
        (16.0, name, 16.0 + name + 8.0, filter)
    }

    fn new_folder_rect(&self, width: f32, height: f32) -> Option<(f32, f32, f32, f32)> {
        self.request.save.then_some((width - 112.0, height - FOOTER_H - ui::STATUS_H + 3.0, 100.0, 22.0))
    }

    fn thumb_job(e: &Entry, scale: f32) -> thumbs::Job {
        thumbs::Job { path: e.path.clone(), kind: e.kind, mtime: e.mtime, size: thumbs::bucket((TILE * scale).ceil() as u32).1 }
    }

    fn request_thumbnails(&mut self, width: f32, height: f32, scale: f32) {
        let Some(thumbnailer) = &self.thumbnailer else { return };
        let jobs: Vec<_> = self.entries[self.view(width, height).visible_range(1.5)].iter()
            .filter(|e| e.kind.thumbnailable()).map(|e| Self::thumb_job(e, scale))
            .filter(|job| !self.thumbnails.contains_key(job)).collect();
        if jobs != self.pending { thumbnailer.request(jobs.clone()); self.pending = jobs; }
    }

    fn text(&self, c: &mut Canvas, text: &str, x: f32, y: f32, size: f32, width: f32) {
        c.text(&self.fonts, &Canvas::ellipsize(&self.fonts, text, size, Weight::Regular, width.max(1.0)), x, y, size, Weight::Regular, Align::Start, self.palette.on_surface);
    }

    fn render(&mut self, c: &mut Canvas, width: f32, height: f32, scale: f32) {
        self.clamp_scroll(width, height);
        let p = &self.palette;
        let view = self.view(width, height);
        view.draw(c, &|e| self.thumbnails.get(&Self::thumb_job(e, scale)).cloned().flatten());
        if let Some(i) = self.focus {
            let (x, y, w, h) = view.item_rect(i);
            let top = ui::TOOLBAR_H + if self.mode == ViewMode::List { ui::HEADER_H } else { 0.0 };
            let bottom = height - FOOTER_H - ui::STATUS_H;
            if y >= top && y + h <= bottom {
                c.rounded_rect_outline(x + 3.0, y + 2.0, w - 6.0, h - 4.0, 10.0, 1.5, p.primary);
            }
        }
        if let Some(editor) = &self.location { editor.draw(c, &self.fonts, p, 172.0, width - 468.0); }
        if let Some(editor) = &self.search { editor.draw(c, &self.fonts, p, width - 288.0, 232.0); }
        else if !self.query.is_empty() {
            { c.rounded_rect(width - 288.0, 8.0, 232.0, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(width - 288.0, 8.0, 232.0, 36.0, 18.0, 1.0, p.outline_variant) };
            c.symbol(Symbol::Search, width - 268.0, 26.0, 16.0, p.on_surface_variant);
            self.text(c, &self.query, width - 250.0, 26.0, 13.0, 182.0);
        }
        let status_y = height - FOOTER_H - ui::STATUS_H;
        // Repaint the shared status strip to clip partially visible rows.
        c.rounded_rect(0.0, status_y, width, ui::STATUS_H + FOOTER_H, 0.0, p.surface_container_low);
        c.rounded_rect(0.0, status_y, width, 1.0, 0.0, p.outline_variant);
        let status = if !self.error.is_empty() { self.error.clone() }
            else if self.selected.is_empty() { format!("{} items", self.entries.len()) }
            else { format!("{} items · {} selected", self.entries.len(), self.selected.len()) };
        self.text(c, &status, 16.0, status_y + 14.0, 12.0, width - 140.0);
        let fy = height - FOOTER_H;
        c.rounded_rect(0.0, fy, width, 1.0, 0.0, p.outline_variant.with_alpha(0.6));
        let filter = self.request.filters.get(self.request.filter).map(|f| f.0.as_str()).unwrap_or(if self.request.directory { "Folders" } else { "All files" });
        let (name_x, name_w, filter_x, fw) = self.footer_fields(width);
        if fw > 0.0 {
            { c.rounded_rect(filter_x, fy + 14.0, fw, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(filter_x, fy + 14.0, fw, 36.0, 18.0, 1.0, p.outline_variant) };
            self.text(c, filter, filter_x + 16.0, fy + 32.0, 13.0, fw - 56.0);
            if self.request.filters.len() > 1 { c.symbol(Symbol::ChevronRight, filter_x + fw - 15.0, fy + 32.0, 16.0, p.on_surface_variant); }
        }
        if let Some(editor) = &self.name {
            if self.location.is_none() && self.search.is_none() { editor.draw_at(c, &self.fonts, p, name_x, fy + 14.0, name_w); }
            else {
                { c.rounded_rect(name_x, fy + 14.0, name_w, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(name_x, fy + 14.0, name_w, 36.0, 18.0, 1.0, p.outline_variant) };
                self.text(c, &editor.text, name_x + 16.0, fy + 32.0, 13.0, name_w - 32.0);
            }
        }
        if let Some((x, y, w, h)) = self.new_folder_rect(width, height) {
            { c.rounded_rect(x, y, w, h, 11.0, p.surface_container_highest); c.rounded_rect_outline(x, y, w, h, 11.0, 1.0, p.outline_variant) };
            c.text(&self.fonts, "New folder", x + w / 2.0, y + h / 2.0, 12.0, Weight::Medium, Align::Center, p.on_surface);
        }
        { c.rounded_rect(width - 252.0, fy + 14.0, 112.0, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(width - 252.0, fy + 14.0, 112.0, 36.0, 18.0, 1.0, p.outline_variant) };
        c.text(&self.fonts, "Cancel", width - 196.0, fy + 32.0, 13.0, Weight::Medium, Align::Center, p.on_surface);
        c.rounded_rect(width - 128.0, fy + 14.0, 112.0, 36.0, 18.0, p.accent_fill().0);
        let label = if self.confirm.is_some() { "Replace" }
            else if self.request.accept_label.is_empty() { if self.request.save { "Save" } else if self.request.directory { "Select" } else { "Open" } }
            else { &self.request.accept_label };
        let label = Canvas::ellipsize(&self.fonts, label, 13.0, Weight::Medium, 88.0);
        c.text(&self.fonts, &label, width - 72.0, fy + 32.0, 13.0, Weight::Medium, Align::Center, p.accent_fill().1);
    }

    /// Keys for the always-active name field. False passes the key to the file view.
    fn name_key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) -> bool {
        let (key, m) = (event.keysym, ctx.modifiers);
        if self.name.is_none() { return false; }
        if matches!(key, Keysym::Return | Keysym::KP_Enter) { self.accept(ctx); return true; }
        let Some(editor) = self.name.as_mut() else { return false };
        let before = editor.text.clone();
        match key {
            Keysym::v | Keysym::V if m.ctrl => ctx.request_paste(),
            Keysym::c | Keysym::C if m.ctrl => ctx.copy_text(editor.selected_text()),
            Keysym::x | Keysym::X if m.ctrl => { ctx.copy_text(editor.selected_text()); editor.insert(""); }
            Keysym::a | Keysym::A if m.ctrl => editor.key(key, true, m.shift),
            Keysym::BackSpace | Keysym::Delete | Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End if !m.alt => editor.key(key, m.ctrl, m.shift),
            _ if !m.ctrl && !m.alt => {
                let text: String = event.utf8.iter().flat_map(|text| text.chars()).filter(|c| !c.is_control()).collect();
                if text.is_empty() { return false; }
                editor.insert(&text);
            }
            _ => return false,
        }
        if editor.text != before { self.name_edited(); }
        true
    }

    fn update_search(&mut self) {
        if let Some(editor) = &self.search {
            self.query = editor.text.clone();
            self.reload(true);
            self.scroll = 0.0;
        }
    }
}

impl App for Picker {
    fn app_id(&self) -> &'static str { "lumen-picker" }
    fn title(&self) -> String { if self.request.title.is_empty() { if self.request.save { "Save file".into() } else { "Choose a file".into() } } else { self.request.title.clone() } }
    fn initial_size(&self) -> (u32,u32) { (1060, 720) }
    fn min_size(&self) -> (u32,u32) { (720, 460) }
    fn started(&mut self, ctx: &mut Ctx<Self>) {
        let (tx, rx) = channel::channel::<thumbs::ThumbResult>();
        self.thumbnailer = Some(thumbs::Thumbnailer::new(tx));
        let sender = ctx.sender();
        std::thread::spawn(move || {
            while let Ok(result) = rx.recv() {
                if sender.send(Box::new(move |app: &mut Self, ctx| {
                    if app.entries.iter().any(|e| e.path == result.job.path && e.mtime == result.job.mtime) {
                        app.thumbnails.insert(result.job, result.image);
                        ctx.redraw();
                    }
                })).is_err() { break; }
            }
        });
    }
    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        self.request_thumbnails(ctx.width, ctx.height, ctx.scale);
        self.render(c, ctx.width, ctx.height, ctx.scale);
    }

    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        let key = event.keysym;
        let m = ctx.modifiers;
        if m.ctrl && matches!(key, Keysym::l | Keysym::L) {
            self.begin_location();
        } else if self.location.is_some() || self.search.is_some() {
            match key {
                Keysym::Escape => {
                    if self.location.take().is_none() { self.search = None; self.query.clear(); self.reload(true); }
                }
                Keysym::Return | Keysym::KP_Enter => {
                    if self.location.is_some() { self.submit_location(); } else { self.search = None; }
                }
                Keysym::v | Keysym::V if m.ctrl => ctx.request_paste(),
                Keysym::c | Keysym::C | Keysym::x | Keysym::X if m.ctrl => {
                    let editor = self.location.as_mut().or(self.search.as_mut()).unwrap();
                    ctx.copy_text(editor.selected_text());
                    if matches!(key, Keysym::x | Keysym::X) { editor.insert(""); self.update_search(); }
                }
                _ => {
                    let editor = self.location.as_mut().or(self.search.as_mut()).unwrap();
                    editor.key(key, m.ctrl, m.shift);
                    if !m.ctrl && !m.alt && let Some(text) = &event.utf8 {
                        let text: String = text.chars().filter(|c| !c.is_control()).collect();
                        if !text.is_empty() { editor.insert(&text); }
                    }
                    self.update_search();
                }
            }
        } else if !self.name_key(event, ctx) {
            match key {
                Keysym::Escape => ctx.close(), // No stdout means portal cancellation.
                Keysym::h | Keysym::H if m.ctrl => { self.hidden = !self.hidden; self.reload(true); }
                Keysym::f | Keysym::F if m.ctrl => self.search = Some(Editor::new(self.query.clone())),
                Keysym::a | Keysym::A if m.ctrl && self.request.multiple => self.selected = self.entries.iter().enumerate().filter(|(_, e)| e.is_dir == self.request.directory).map(|(i,_)| i).collect(),
                Keysym::Return | Keysym::KP_Enter if m.ctrl => self.accept(ctx),
                Keysym::Return | Keysym::KP_Enter => self.activate(ctx),
                Keysym::space => if let Some(i) = self.focus { self.select(i, true, m.shift); },
                Keysym::Left if m.alt => self.history(false),
                Keysym::Right if m.alt => self.history(true),
                Keysym::BackSpace | Keysym::Up if key == Keysym::BackSpace || m.alt => if let Some(parent) = self.folder.parent() { self.navigate(parent.to_owned(), true); },
                Keysym::F5 => { self.thumbnails.clear(); self.reload(true); }
                Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down | Keysym::Home | Keysym::End => { self.move_focus(key, m.shift, ctx.width, ctx.height); self.sync_name(); }
                _ => {}
            }
        }
        ctx.redraw();
    }

    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        match event {
            Pointer::Press { x, y, button: BTN_LEFT } => {
                let fy = ctx.height - FOOTER_H;
                let (name_x, name_w, filter_x, filter_w) = self.footer_fields(ctx.width);
                if (fy + 14.0..fy + 50.0).contains(&y) {
                    if (ctx.width - 128.0..ctx.width - 16.0).contains(&x) { self.accept(ctx); }
                    else if (ctx.width - 252.0..ctx.width - 140.0).contains(&x) { ctx.close(); }
                    else if (name_x..name_x + name_w).contains(&x) { self.location = None; self.search = None; }
                    else if (filter_x..filter_x + filter_w).contains(&x) && self.request.filters.len() > 1 {
                        self.request.filter = (self.request.filter + 1) % self.request.filters.len(); self.reload(true);
                    }
                } else if self.new_folder_rect(ctx.width, ctx.height).is_some_and(|(rx, ry, rw, rh)| (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y)) {
                    self.begin_new_folder();
                } else {
                    let hit = self.hit(x, y, ctx.width, ctx.height);
                    if !matches!(hit, Some(Hit::PathBar | Hit::Search)) { self.location = None; self.search = None; }
                    match hit {
                        Some(Hit::Back) => self.history(false),
                        Some(Hit::Forward) => self.history(true),
                        Some(Hit::Up) => if let Some(parent) = self.folder.parent() { self.navigate(parent.to_owned(), true); },
                        Some(Hit::Refresh) => { self.thumbnails.clear(); self.reload(true); }
                        Some(Hit::Crumb(i)) => {
                            let path = self.view(ctx.width, ctx.height).crumb_rects().get(i).map(|c| c.3.clone());
                            if let Some(path) = path { self.navigate(path, true); }
                        }
                        Some(Hit::PathBar) => self.begin_location(),
                        Some(Hit::Search) => { self.location = None; self.search = Some(Editor::new(self.query.clone())); }
                        Some(Hit::Side(i)) => { self.navigate(self.side[i].path.clone(), true); }
                        Some(Hit::ViewToggle) => {
                            self.mode = if self.mode == ViewMode::Grid { ViewMode::List } else { ViewMode::Grid };
                            self.last_click = None;
                            self.clamp_scroll(ctx.width, ctx.height);
                            if let Some(i) = self.focus { self.ensure_visible(i, ctx.width, ctx.height); }
                        }
                        Some(Hit::Header(sort)) => { self.sort = sort; self.reload(true); }
                        Some(Hit::Item(i)) => {
                            let double = !ctx.modifiers.ctrl && !ctx.modifiers.shift && self.last_click.is_some_and(|(old, time)| old == i && time.elapsed() < Duration::from_millis(400));
                            self.select(i, ctx.modifiers.ctrl, ctx.modifiers.shift);
                            self.sync_name();
                            self.last_click = Some((i, Instant::now()));
                            if double { self.last_click = None; self.activate(ctx); }
                        }
                        Some(Hit::Empty) => { self.selected.clear(); self.focus = None; self.anchor = None; self.last_click = None; }
                        _ => {}
                    }
                }
                ctx.redraw();
            }
            Pointer::Motion { x, y } => {
                let hit = self.hit(x, y, ctx.width, ctx.height);
                if hit != self.hover { self.hover = hit; ctx.redraw(); }
            }
            Pointer::Leave => { self.hover = None; ctx.redraw(); }
            Pointer::Scroll { x, y, dy, discrete, .. } if x >= ui::SIDEBAR_W && y >= ui::TOOLBAR_H && y < ctx.height - FOOTER_H - ui::STATUS_H => {
                self.scroll += if discrete != 0 { discrete as f32 * 48.0 } else { dy };
                self.clamp_scroll(ctx.width, ctx.height); self.last_click = None; ctx.redraw();
            }
            _ => {}
        }
    }
    fn paste(&mut self, text: String, ctx: &mut Ctx<Self>) {
        if let Some(editor) = self.location.as_mut().or(self.search.as_mut()) { editor.insert(&text); self.update_search(); ctx.redraw(); }
        else if let Some(editor) = self.name.as_mut() { editor.insert(&text); self.name_edited(); ctx.redraw(); }
    }
    fn palette_changed(&mut self, p: AppPalette) { self.palette = p; }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let request = match args.next().as_deref() {
        Some("--request") => match args.next().and_then(|s| serde_json::from_str::<Request>(&s).ok()) {
            Some(r) => r, None => { eprintln!("Invalid picker request"); std::process::exit(2); }
        },
        None => Request { title: "Choose a file".into(), accept_label: "Open".into(), ..Request::default() },
        _ => { eprintln!("Usage: lumen-picker [--request JSON]"); std::process::exit(2); }
    };
    lumen_app::run(Picker::new(request));
}

#[cfg(test)]
mod tests;
