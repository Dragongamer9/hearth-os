//! Layout, drawing and hit testing for the Files window.

use std::path::PathBuf;

use lumen_app::Editor;
use lumen_ui::{
    Color,
    canvas::{Align, Canvas, Fonts, Symbol, Weight, rounded_rect_path},
    palette::AppPalette,
};
use tiny_skia::Pixmap;

use crate::{
    kind::{Kind, ext},
    model::{Entry, SortBy, human_size},
};

pub const TOOLBAR_H: f32 = 52.0;
pub const SIDEBAR_W: f32 = 220.0;
pub const STATUS_H: f32 = 28.0;
pub const ROW_H: f32 = 36.0;
pub const HEADER_H: f32 = 32.0;
pub const SIDE_ROW: f32 = 36.0;

// Folders keep their familiar file-manager yellow instead of inheriting the
// wallpaper/accent palette. This also keeps folder icons consistent in dark
// and light themes.
const FOLDER_BACK: Color = Color::rgba(0.86, 0.58, 0.10, 1.0);
const FOLDER_FRONT: Color = Color::rgba(0.98, 0.75, 0.20, 1.0);
const FOLDER_GLYPH: Color = Color::rgba(0.34, 0.22, 0.04, 1.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Grid,
    List,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    Path,
    Search,
    Rename(PathBuf),
    NewFolder(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub field: Field,
    pub text: String,
    pub select_all: bool,
    /// The search box's caret and selection. `text` mirrors its contents.
    pub search: Option<Editor>,
}

impl Edit {
    pub fn search(text: String) -> Self {
        Self { field: Field::Search, search: Some(Editor::at_end(text.clone())), text, select_all: false }
    }

    pub fn new_folder(cwd: &std::path::Path) -> Self {
        let path = crate::model::unique_name(cwd, "New folder");
        let text = path.file_name().unwrap().to_string_lossy().into_owned();
        Self { field: Field::NewFolder(path), text, select_all: true, search: None }
    }

    /// A UI-only entry; no filesystem mutation happens until Enter.
    pub fn pending_folder(&self) -> Option<Entry> {
        let Field::NewFolder(path) = &self.field else { return None; };
        Some(Entry {
            path: path.clone(),
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            kind: Kind::Folder,
            is_dir: true,
            size: 0,
            mtime: 0,
            hidden: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Back,
    Forward,
    Up,
    Refresh,
    Crumb(usize),
    Copy,
    Paste,
    PathBar,
    Search,
    ViewToggle,
    Side(usize),
    Item(usize),
    Empty,
    Header(SortBy),
    Menu(usize),
    MenuBackdrop,
}

pub struct SideItem {
    pub label: String,
    pub path: PathBuf,
    pub symbol: Symbol,
    pub section: Option<&'static str>,
}

pub struct Menu {
    pub x: f32,
    pub y: f32,
    pub items: Vec<(String, crate::MenuCmd)>,
}

/// Everything the renderer needs, borrowed from the app state.
pub struct View<'a> {
    pub width: f32,
    pub height: f32,
    pub palette: &'a AppPalette,
    pub fonts: &'a Fonts,
    pub cwd: &'a std::path::Path,
    pub entries: &'a [Entry],
    pub selected: &'a std::collections::BTreeSet<usize>,
    pub mode: ViewMode,
    pub tile: f32,
    pub scroll: f32,
    pub sort: SortBy,
    pub side: &'a [SideItem],
    pub hover: Option<&'a Hit>,
    pub edit: Option<&'a Edit>,
    pub can_back: bool,
    pub can_forward: bool,
    pub file_actions: bool,
    pub can_paste: bool,
    pub path_selected: bool,
    pub menu: Option<&'a Menu>,
    pub status: &'a str,
}

impl View<'_> {
    pub fn content_rect(&self) -> (f32, f32, f32, f32) {
        (SIDEBAR_W, TOOLBAR_H, self.width - SIDEBAR_W, self.height - TOOLBAR_H - STATUS_H)
    }

    fn tile_w(&self) -> f32 {
        self.tile + 28.0
    }

    fn tile_h(&self) -> f32 {
        self.tile + 52.0
    }

    pub fn columns(&self) -> usize {
        let (_, _, w, _) = self.content_rect();
        (((w - 16.0) / self.tile_w()).floor() as usize).max(1)
    }

    pub fn row_height(&self) -> f32 {
        match self.mode {
            ViewMode::Grid => self.tile_h(),
            ViewMode::List => ROW_H,
        }
    }

    pub fn content_height(&self) -> f32 {
        match self.mode {
            ViewMode::Grid => self.entries.len().div_ceil(self.columns()) as f32 * self.tile_h() + 16.0,
            ViewMode::List => HEADER_H + self.entries.len() as f32 * ROW_H + 8.0,
        }
    }

    /// Item rect in window coordinates.
    pub fn item_rect(&self, i: usize) -> (f32, f32, f32, f32) {
        let (cx, cy, cw, _) = self.content_rect();
        match self.mode {
            ViewMode::Grid => {
                let cols = self.columns();
                let gap = (cw - 16.0 - cols as f32 * self.tile_w()) / cols as f32;
                let x = cx + 8.0 + (i % cols) as f32 * (self.tile_w() + gap) + gap / 2.0;
                let y = cy + 8.0 + (i / cols) as f32 * self.tile_h() - self.scroll;
                (x, y, self.tile_w(), self.tile_h())
            }
            ViewMode::List => (cx, cy + HEADER_H + i as f32 * ROW_H - self.scroll, cw, ROW_H),
        }
    }

    /// Indices of items at least partly on screen, plus `ahead` screens below.
    pub fn visible_range(&self, ahead: f32) -> std::ops::Range<usize> {
        let (_, _, _, ch) = self.content_rect();
        let rh = self.row_height();
        let per_row = if self.mode == ViewMode::Grid { self.columns() } else { 1 };
        let first_row = (self.scroll / rh).floor().max(0.0) as usize;
        let rows = ((ch * (1.0 + ahead)) / rh).ceil() as usize + 1;
        let start = first_row * per_row;
        let end = ((first_row + rows) * per_row).min(self.entries.len());
        start.min(end)..end
    }

    fn crumbs(&self) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        let home = crate::model::home();
        let mut acc = PathBuf::new();
        let rel = self.cwd.strip_prefix(&home).ok();
        if let Some(rel) = rel {
            out.push(("Home".to_string(), home.clone()));
            acc = home;
            for c in rel.components() {
                acc.push(c);
                out.push((c.as_os_str().to_string_lossy().into_owned(), acc.clone()));
            }
        } else {
            for c in self.cwd.components() {
                acc.push(c);
                let label = c.as_os_str().to_string_lossy().into_owned();
                out.push((if label == "/" { "File System".into() } else { label }, acc.clone()));
            }
        }
        out
    }

    pub fn crumb_rects(&self) -> Vec<(f32, f32, String, PathBuf)> {
        let mut x = 182.0;
        let max = self.width - 300.0;
        let mut out = Vec::new();
        for (label, path) in self.crumbs() {
            let w = Canvas::text_width(self.fonts, &label, 13.0, Weight::Regular) + 20.0;
            out.push((x, w, label, path));
            x += w + 14.0;
        }
        // Keep the deepest crumbs visible if the path is long.
        let overflow = (x - max).max(0.0);
        for c in out.iter_mut() {
            c.0 -= overflow;
        }
        out.retain(|c| c.0 >= 176.0);
        out
    }

    pub fn side_rects(&self) -> Vec<(f32, usize)> {
        let mut y = TOOLBAR_H + 8.0;
        let mut out = Vec::new();
        for (i, item) in self.side.iter().enumerate() {
            if item.section.is_some() {
                y += 30.0;
            }
            out.push((y, i));
            y += SIDE_ROW;
        }
        out
    }

    pub fn menu_rect(&self) -> Option<(f32, f32, f32, f32)> {
        let m = self.menu?;
        let w = 240.0;
        let h = m.items.len() as f32 * 36.0 + 12.0;
        let x = m.x.min(self.width - w - 4.0).max(4.0);
        let y = if m.y + h > self.height - 4.0 { (m.y - h).max(4.0) } else { m.y };
        Some((x, y, w, h))
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if let Some((mx, my, mw, mh)) = self.menu_rect() {
            if x >= mx && x < mx + mw && y >= my && y < my + mh {
                let i = ((y - my - 6.0) / 36.0).floor();
                return (i >= 0.0 && (i as usize) < self.menu.unwrap().items.len()).then(|| Hit::Menu(i as usize));
            }
            return Some(Hit::MenuBackdrop);
        }
        if y < TOOLBAR_H {
            let in_btn = |bx: f32| x >= bx && x < bx + 36.0 && (8.0..44.0).contains(&y);
            if in_btn(8.0) {
                return Some(Hit::Back);
            }
            if in_btn(48.0) {
                return Some(Hit::Forward);
            }
            if in_btn(88.0) {
                return Some(Hit::Up);
            }
            if in_btn(128.0) {
                return Some(Hit::Refresh);
            }
            if x >= self.width - 48.0 {
                return Some(Hit::ViewToggle);
            }
            if self.file_actions && (168.0..216.0).contains(&x) && (8.0..44.0).contains(&y) { return Some(Hit::Copy); }
            if self.file_actions && (220.0..268.0).contains(&x) && (8.0..44.0).contains(&y) { return Some(Hit::Paste); }
            let (px, pw, sx, sw) = toolbar_fields(self.width, self.file_actions);
            if x >= sx && x < sx + sw {
                return Some(Hit::Search);
            }
            if x >= px && x < px + pw {
                if !self.file_actions { for (i,(cx,cw,_,_)) in self.crumb_rects().iter().enumerate() { if x>=*cx && x<cx+cw {return Some(Hit::Crumb(i));} } }
                return Some(Hit::PathBar);
            }
            return None;
        }
        if y >= self.height - STATUS_H {
            return None;
        }
        if x < SIDEBAR_W {
            for (sy, i) in self.side_rects() {
                if y >= sy && y < sy + SIDE_ROW {
                    return Some(Hit::Side(i));
                }
            }
            return None;
        }
        let (_, cy, cw, _) = self.content_rect();
        if self.mode == ViewMode::List && y < cy + HEADER_H {
            let rel = (x - SIDEBAR_W) / cw;
            return Some(Hit::Header(if rel < 0.5 {
                SortBy::Name
            } else if rel < 0.7 {
                SortBy::Modified
            } else if rel < 0.86 {
                SortBy::Type
            } else {
                SortBy::Size
            }));
        }
        for i in self.visible_range(0.0) {
            let (ix, iy, iw, ih) = self.item_rect(i);
            if x >= ix && x < ix + iw && y >= iy && y < iy + ih {
                return Some(Hit::Item(i));
            }
        }
        Some(Hit::Empty)
    }

    pub fn draw(&self, c: &mut Canvas, thumb: &dyn Fn(&Entry) -> Option<Pixmap>) {
        let p = self.palette;
        let f = self.fonts;
        c.rounded_rect(0.0, 0.0, self.width, self.height, 0.0, p.surface);

        self.draw_content(c, thumb);

        // Sidebar.
        c.rounded_rect(0.0, TOOLBAR_H, SIDEBAR_W, self.height - TOOLBAR_H, 0.0, p.surface_container_low);
        c.rounded_rect(0.0 + SIDEBAR_W - 1.0, TOOLBAR_H, 1.0, self.height - TOOLBAR_H, 0.0, p.outline_variant);
        for (y, i) in self.side_rects() {
            let item = &self.side[i];
            if let Some(section) = item.section {
                c.text(f, section, 20.0, y - 14.0, 12.0, Weight::Medium, Align::Start, p.on_surface_variant);
            }
            let active = item.path == self.cwd;
            if active {
                c.rounded_rect(8.0, y, SIDEBAR_W - 16.0, SIDE_ROW - 2.0, 18.0, p.secondary_container);
            } else if self.hover == Some(&Hit::Side(i)) {
                c.rounded_rect(8.0, y, SIDEBAR_W - 16.0, SIDE_ROW - 2.0, 18.0, p.secondary_container.with_alpha(0.3));
            }
            let icon_fg = if item.symbol == Symbol::Folder && item.label != "Home" {
                FOLDER_FRONT
            } else {
                p.on_surface
            };
            c.symbol(item.symbol, 32.0, y + SIDE_ROW / 2.0 - 1.0, 18.0, icon_fg);
            let label = Canvas::ellipsize(f, &item.label, 13.0, Weight::Regular, SIDEBAR_W - 72.0);
            c.text(f, &label, 52.0, y + SIDE_ROW / 2.0 - 1.0, 13.0, if active { Weight::Medium } else { Weight::Regular }, Align::Start, if active { p.on_secondary_container } else { p.on_surface });
        }

        // Toolbar.
        c.rounded_rect(0.0, 0.0, self.width, TOOLBAR_H, 0.0, p.surface_container);
        c.rounded_rect(0.0, 0.0 + TOOLBAR_H - 1.0, self.width, 1.0, 0.0, p.outline_variant);
        let btn = |c: &mut Canvas, x: f32, hit: Hit, sym: Symbol, enabled: bool| {
            if enabled && self.hover == Some(&hit) {
                c.circle(x + 18.0, 26.0, 18.0, p.secondary_container.with_alpha(0.3));
            }
            let fg = if enabled { p.on_surface } else { p.on_surface.with_alpha(0.38) };
            c.symbol(sym, x + 18.0, 26.0, 20.0, fg);
        };
        btn(c, 8.0, Hit::Back, Symbol::ArrowLeft, self.can_back);
        btn(c, 48.0, Hit::Forward, Symbol::ArrowRight, self.can_forward);
        btn(c, 88.0, Hit::Up, Symbol::ArrowUp, self.cwd.parent().is_some());
        btn(c, 128.0, Hit::Refresh, Symbol::Restart, true);

        if self.file_actions {
            for (x, hit, label, enabled) in [(168.0, Hit::Copy, "Copy", !self.selected.is_empty()), (220.0, Hit::Paste, "Paste", self.can_paste)] {
            if enabled && self.hover == Some(&hit) { c.rounded_rect(x, 8.0, 48.0, 36.0, 18.0, p.secondary_container.with_alpha(0.3)); }
            c.text(f, label, x+24.0, 26.0, 12.0, Weight::Medium, Align::Center, if enabled {p.on_surface} else {p.on_surface.with_alpha(0.38)});
        }

        }

        // Click the address to select its complete editable path.
        let (px, pw, sx, sw) = toolbar_fields(self.width, self.file_actions);
        let editing_path = self.edit.filter(|e| e.field == Field::Path);
        { c.rounded_rect(px, 8.0, pw, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(px, 8.0, pw, 36.0, 18.0, 1.0, p.outline_variant) };
        if !self.file_actions && editing_path.is_none() {
            let crumbs = self.crumb_rects();
            let last = crumbs.len().saturating_sub(1);
            for (i, (cx, cw, label, _)) in crumbs.iter().enumerate() {
                if self.hover == Some(&Hit::Crumb(i)) {
                    c.rounded_rect(*cx, 12.0, *cw, 28.0, 14.0, p.secondary_container.with_alpha(0.3));
                }
                let w = if i == last { Weight::Medium } else { Weight::Regular };
                c.text(f, label, cx + cw / 2.0, 26.0, 13.0, w, Align::Center, p.on_surface);
                if i != last {
                    c.symbol(Symbol::ChevronRight, cx + cw + 7.0, 26.0, 12.0, p.on_surface_variant);
                }
            }
        } else {
        let path_text = editing_path.map(|e|e.text.as_str()).unwrap_or_else(||self.cwd.to_str().unwrap_or(""));
        let label = Canvas::ellipsize(f, path_text, 13.0, Weight::Regular, (pw-32.0).max(1.0));
        let selected = editing_path.is_some() && self.path_selected;
        let tw = Canvas::text_width(f, &label, 13.0, Weight::Regular);
        if selected { c.rounded_rect(px+14.0, 16.0, tw+4.0, 20.0, 2.0, p.secondary_container); }
        c.text(f, &label, px+16.0, 26.0, 13.0, Weight::Regular, Align::Start, if selected {p.on_secondary_container} else {p.on_surface});
        if editing_path.is_some() {
            if !selected { c.rounded_rect(px+17.0+tw, 16.0, 1.5, 20.0, 0.0, p.primary); }
            c.rounded_rect_outline(px, 8.0, pw, 36.0, 18.0, 2.0, p.primary);
        }

        }

        // Search.
        let editing_search = self.edit.filter(|e| e.field == Field::Search);
        if let Some(editor) = editing_search.and_then(|e| e.search.as_ref()) {
            editor.draw(c, f, p, sx, sw);
        } else {
            { c.rounded_rect(sx, 8.0, sw, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(sx, 8.0, sw, 36.0, 18.0, 1.0, p.outline_variant) };
            c.symbol(Symbol::Search, sx + 20.0, 26.0, 16.0, p.on_surface_variant);
            let name = self.cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
            let label = Canvas::ellipsize(f, &format!("Search {name}"), 13.0, Weight::Regular, sw - 52.0);
            c.text(f, &label, sx + 38.0, 26.0, 13.0, Weight::Regular, Align::Start, p.on_surface_variant);
        }
        btn(
            c,
            self.width - 46.0,
            Hit::ViewToggle,
            if self.mode == ViewMode::Grid { Symbol::List } else { Symbol::Grid },
            true,
        );

        // Status bar.
        let sy = self.height - STATUS_H;
        c.rounded_rect(0.0, sy, self.width, STATUS_H, 0.0, p.surface_container_low);
        c.rounded_rect(0.0, sy, self.width, 1.0, 0.0, p.outline_variant);
        c.text(f, self.status, 16.0, sy + STATUS_H / 2.0, 12.0, Weight::Regular, Align::Start, p.on_surface_variant);

        self.draw_menu(c);
    }

    fn draw_content(&self, c: &mut Canvas, thumb: &dyn Fn(&Entry) -> Option<Pixmap>) {
        let p = self.palette;
        let f = self.fonts;
        let (cx, cy, cw, ch) = self.content_rect();
        if self.entries.is_empty() {
            let msg = if self.edit.is_some_and(|e| e.field == Field::Search && !e.text.is_empty()) {
                "No matches"
            } else {
                "This folder is empty"
            };
            c.text(f, msg, cx + cw / 2.0, cy + ch / 2.0, 15.0, Weight::Regular, Align::Center, p.on_surface_variant);
        }
        let renaming = self.edit.and_then(|e| match &e.field {
            Field::Rename(path) | Field::NewFolder(path) => Some((path, e)),
            _ => None,
        });
        for i in self.visible_range(0.0) {
            let e = &self.entries[i];
            let (x, y, w, h) = self.item_rect(i);
            let selected = self.selected.contains(&i);
            let hovered = self.hover == Some(&Hit::Item(i));
            let rename_edit = renaming.as_ref().filter(|(p, _)| **p == e.path).map(|(_, edit)| *edit);
            match self.mode {
                ViewMode::Grid => {
                    if selected {
                        c.rounded_rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 12.0, p.secondary_container);
                    } else if hovered {
                        c.rounded_rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 12.0, p.secondary_container.with_alpha(0.3));
                    }
                    let (bx, by, bs) = (x + 14.0, y + 10.0, self.tile);
                    match thumb(e) {
                        Some(img) => draw_thumb(c, &img, bx, by, bs, e, p),
                        None => draw_icon(c, f, e, bx, by, bs, p),
                    }
                    let fg = if selected { p.on_secondary_container } else { p.on_surface };
                    match rename_edit {
                        Some(edit) => draw_field(c, f, edit, x + 6.0, by + bs + 8.0, w - 12.0, p),
                        None => {
                            let (l1, l2) = two_lines(f, &e.name, w - 12.0);
                            c.text(f, &l1, x + w / 2.0, by + bs + 16.0, 12.5, Weight::Regular, Align::Center, fg);
                            if !l2.is_empty() {
                                c.text(f, &l2, x + w / 2.0, by + bs + 32.0, 12.5, Weight::Regular, Align::Center, fg);
                            }
                        }
                    }
                }
                ViewMode::List => {
                    if y + h < cy + HEADER_H {
                        continue;
                    }
                    if selected {
                        c.rounded_rect(x + 8.0, y + 1.0, w - 16.0, h - 2.0, 8.0, p.secondary_container);
                    } else if hovered {
                        c.rounded_rect(x + 8.0, y + 1.0, w - 16.0, h - 2.0, 8.0, p.secondary_container.with_alpha(0.3));
                    }
                    match thumb(e) {
                        Some(img) => draw_thumb(c, &img, x + 20.0, y + 6.0, 24.0, e, p),
                        None => draw_icon(c, f, e, x + 20.0, y + 6.0, 24.0, p),
                    }
                    let fg = if selected { p.on_secondary_container } else { p.on_surface };
                    let col = |r: f32| x + w * r;
                    match rename_edit {
                        Some(edit) => draw_field(c, f, edit, x + 54.0, y + 4.0, w * 0.5 - 60.0, p),
                        None => {
                            let name = Canvas::ellipsize(f, &e.name, 13.0, Weight::Regular, w * 0.5 - 64.0);
                            c.text(f, &name, x + 56.0, y + h / 2.0, 13.0, Weight::Regular, Align::Start, fg);
                        }
                    }
                    let date = chrono::DateTime::from_timestamp(e.mtime as i64, 0)
                        .map(|d| d.with_timezone(&chrono::Local).format("%-m/%-d/%Y %-I:%M %p").to_string())
                        .unwrap_or_default();
                    let sub = p.on_surface_variant;
                    c.text(f, &date, col(0.5), y + h / 2.0, 12.5, Weight::Regular, Align::Start, sub);
                    c.text(f, e.kind.label(), col(0.7), y + h / 2.0, 12.5, Weight::Regular, Align::Start, sub);
                    if !e.is_dir {
                        c.text(f, &human_size(e.size), col(1.0) - 24.0, y + h / 2.0, 12.5, Weight::Regular, Align::End, sub);
                    }
                }
            }
        }
        if self.mode == ViewMode::List {
            c.rounded_rect(cx, cy, cw, HEADER_H, 0.0, p.surface);
            let col = |r: f32| cx + cw * r;
            for (label, x, sort, align) in [
                ("Name", cx + 56.0, SortBy::Name, Align::Start),
                ("Date modified", col(0.5), SortBy::Modified, Align::Start),
                ("Type", col(0.7), SortBy::Type, Align::Start),
                ("Size", col(1.0) - 24.0, SortBy::Size, Align::End),
            ] {
                let active = self.sort == sort;
                let fg = if active { p.primary } else { p.on_surface_variant };
                c.text(f, label, x, cy + HEADER_H / 2.0, 12.0, Weight::Medium, align, fg);
            }
            c.rounded_rect(cx + 8.0, cy + HEADER_H - 1.0, cw - 16.0, 1.0, 0.0, p.outline_variant);
        }
        // Scrollbar.
        let total = self.content_height();
        if total > ch {
            let thumb_h = (ch * ch / total).max(32.0);
            let ty = cy + (ch - thumb_h) * (self.scroll / (total - ch)).clamp(0.0, 1.0);
            c.rounded_rect(cx + cw - 8.0, ty, 4.0, thumb_h, 2.0, p.outline.with_alpha(0.5));
        }
    }

    fn draw_menu(&self, c: &mut Canvas) {
        let (Some(menu), Some((x, y, w, h))) = (self.menu, self.menu_rect()) else { return };
        let p = self.palette;
        c.shadow(x, y, w, h, 8.0, 8.0, Color::rgba(0.0, 0.0, 0.0, 1.0));
        // Same surface + outline as the Alt-Tab switcher (white in light mode).
        c.rounded_rect(x, y, w, h, 8.0, p.surface);
        c.rounded_rect_outline(x, y, w, h, 8.0, 1.0, p.outline_variant.with_alpha(0.6));
        for (i, (label, _)) in menu.items.iter().enumerate() {
            let iy = y + 6.0 + i as f32 * 36.0;
            if self.hover == Some(&Hit::Menu(i)) {
                c.rounded_rect(x + 4.0, iy, w - 8.0, 36.0, 6.0, p.secondary_container.with_alpha(0.3));
            }
            let text = Canvas::ellipsize(self.fonts, label, 13.0, Weight::Regular, w - 32.0);
            c.text(self.fonts, &text, x + 16.0, iy + 18.0, 13.0, Weight::Regular, Align::Start, p.on_surface);
        }
    }
}

fn draw_field(c: &mut Canvas, f: &Fonts, edit: &Edit, x: f32, y: f32, w: f32, p: &AppPalette) {
    { c.rounded_rect(x, y, w, 28.0, 6.0, p.surface_container_highest); c.rounded_rect_outline(x, y, w, 28.0, 6.0, 1.0, p.outline_variant) };
    c.rounded_rect_outline(x, y, w, 28.0, 6.0, 2.0, p.primary);
    let shown = Canvas::ellipsize(f, &edit.text, 12.5, Weight::Regular, w - 16.0);
    let tw = Canvas::text_width(f, &shown, 12.5, Weight::Regular);
    if edit.select_all {
        c.rounded_rect(x + 6.0, y + 4.0, tw + 4.0, 20.0, 2.0, p.secondary_container);
    }
    c.text(f, &shown, x + 8.0, y + 14.0, 12.5, Weight::Regular, Align::Start,
        if edit.select_all { p.on_secondary_container } else { p.on_surface });
    if !edit.select_all {
        c.rounded_rect(x + 9.0 + tw, y + 6.0, 1.5, 16.0, 0.0, p.primary);
    }
}

/// Splits a file name over at most two centred lines.
fn two_lines(f: &Fonts, name: &str, w: f32) -> (String, String) {
    if Canvas::text_width(f, name, 12.5, Weight::Regular) <= w {
        return (name.to_string(), String::new());
    }
    let chars: Vec<char> = name.chars().collect();
    let mut split = chars.len();
    while split > 1 && Canvas::text_width(f, &chars[..split].iter().collect::<String>(), 12.5, Weight::Regular) > w {
        split -= 1;
    }
    // Prefer breaking at a space or separator near the limit.
    if let Some(pos) = chars[..split].iter().rposition(|c| matches!(c, ' ' | '-' | '_' | '.'))
        && pos > split / 2
    {
        split = pos + 1;
    }
    let first: String = chars[..split].iter().collect();
    let rest: String = chars[split..].iter().collect();
    (first.trim_end().to_string(), Canvas::ellipsize(f, rest.trim_start(), 12.5, Weight::Regular, w))
}

/// Room around a tile for the shadow's spread and offset.
const TILE_MARGIN: f32 = 7.0;
const TILE_CACHE_BYTES: usize = 64 * 1024 * 1024;

type TileKey = (PathBuf, u64, u32, u32);

thread_local! {
    /// Shadowed, scaled thumbnails. Drawing these with paths on every frame
    /// costs far more than the rest of the window put together.
    static TILES: std::cell::RefCell<(std::collections::HashMap<TileKey, Pixmap>, usize)> = Default::default();
}

fn draw_tile(c: &mut Canvas, img: &Pixmap, x: f32, y: f32, w: f32, h: f32, e: &Entry) {
    let key = (e.path.clone(), e.mtime, (w * c.scale) as u32, (h * c.scale) as u32);
    let (scale, margin) = (c.scale, TILE_MARGIN);
    TILES.with_borrow_mut(|(tiles, bytes)| {
        if !tiles.contains_key(&key) {
            if *bytes > TILE_CACHE_BYTES {
                tiles.clear();
                *bytes = 0;
            }
            let mut tile = Canvas::new(w + margin * 2.0, h + margin * 2.0, scale);
            tile.shadow(margin, margin, w, h, 6.0, 4.0, Color::rgba(0.0, 0.0, 0.0, 1.0));
            tile.image_cover(img, margin, margin, w, h, 6.0);
            *bytes += tile.pixmap.data().len();
            tiles.insert(key.clone(), tile.pixmap);
        }
        c.blit(&tiles[&key], ((x - margin) * scale).round() as i32, ((y - margin) * scale).round() as i32);
    });
}

fn draw_thumb(c: &mut Canvas, img: &Pixmap, x: f32, y: f32, size: f32, e: &Entry, p: &AppPalette) {
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let s = size / iw.max(ih);
    let (w, h) = (iw * s, ih * s);
    let (dx, dy) = (x + (size - w) / 2.0, y + (size - h) / 2.0);
    if size > 40.0 {
        draw_tile(c, img, dx, dy, w, h, e);
    } else {
        c.image_cover(img, dx, dy, w, h, 2.0);
    }
    if size > 40.0 {
        match e.kind {
            Kind::Video => {
                c.circle(dx + w / 2.0, dy + h / 2.0, size * 0.13, Color::rgba(0.0, 0.0, 0.0, 0.55));
                c.symbol(Symbol::Play, dx + w / 2.0, dy + h / 2.0, size * 0.14, Color::rgba(1.0, 1.0, 1.0, 1.0));
            }
            Kind::Audio => {
                c.circle(dx + w - 14.0, dy + h - 14.0, 11.0, p.primary_container);
                c.symbol(Symbol::Music, dx + w - 14.0, dy + h - 14.0, 13.0, p.on_primary_container);
            }
            _ => {}
        }
    }
}

fn kind_color(kind: Kind) -> Color {
    let hex = match kind {
        Kind::Image | Kind::Svg => 0x2e7d6b,
        Kind::Video => 0xb5446e,
        Kind::Audio => 0x8e5bd6,
        Kind::Pdf => 0xc8432f,
        Kind::Ebook | Kind::Comic => 0x9a6b1f,
        Kind::Document => 0x2f6fd6,
        Kind::Spreadsheet => 0x2f8a4a,
        Kind::Presentation => 0xd0762a,
        Kind::Text => 0x6b7280,
        Kind::Code => 0x3b6c9e,
        Kind::Font => 0x5a4fb3,
        Kind::Archive => 0x8a6a3c,
        Kind::DiskImage => 0x56606e,
        Kind::Executable => 0x4b5563,
        Kind::Folder | Kind::Other => 0x7a7f88,
    };
    Color::from_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Lumen's own file icons: Material-style folders and labelled pages.
fn draw_icon(c: &mut Canvas, f: &Fonts, e: &Entry, x: f32, y: f32, size: f32, _p: &AppPalette) {
    let u = size / 48.0;
    if e.kind == Kind::Folder {
        let back = FOLDER_BACK;
        let front = FOLDER_FRONT;
        c.rounded_rect(x + 3.0 * u, y + 8.0 * u, 18.0 * u, 8.0 * u, 2.5 * u, back);
        c.rounded_rect(x + 3.0 * u, y + 11.0 * u, 42.0 * u, 29.0 * u, 3.5 * u, back);
        c.rounded_rect(x + 3.0 * u, y + 15.0 * u, 42.0 * u, 26.0 * u, 3.5 * u, front);
        if size > 40.0 {
            if let Some(sym) = folder_symbol(&e.name) {
                c.symbol(sym, x + 24.0 * u, y + 28.5 * u, 13.0 * u, FOLDER_GLYPH);
            }
        }
        return;
    }
    let color = kind_color(e.kind);
    let (px, py, pw, ph) = (x + 9.0 * u, y + 3.0 * u, 30.0 * u, 42.0 * u);
    let fold = 9.0 * u;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(px, py);
    pb.line_to(px + pw - fold, py);
    pb.line_to(px + pw, py + fold);
    pb.line_to(px + pw, py + ph);
    pb.line_to(px, py + ph);
    pb.close();
    if let Some(path) = pb.finish() {
        c.fill_path(&path, Color::rgba(0.95, 0.95, 0.97, 1.0));
    }
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(px + pw - fold, py);
    pb.line_to(px + pw - fold, py + fold);
    pb.line_to(px + pw, py + fold);
    pb.close();
    if let Some(path) = pb.finish() {
        c.fill_path(&path, Color::rgba(0.78, 0.79, 0.83, 1.0));
    }
    // Coloured band with the extension.
    if let Some(path) = rounded_rect_path(px - 3.0 * u, py + 22.0 * u, pw + 6.0 * u, 12.0 * u, 2.0 * u) {
        c.fill_path(&path, color);
    }
    if size > 30.0 {
        let raw = ext(&e.path).to_uppercase();
        let label: String = if raw == "APPIMAGE" { "APP".into() } else { raw.chars().take(4).collect() };
        let label = if label.is_empty() { "FILE".to_string() } else { label };
        c.text(f, &label, px + pw / 2.0, py + 28.0 * u, 7.5 * u, Weight::Medium, Align::Center, Color::rgba(1.0, 1.0, 1.0, 1.0));
    }
}

fn folder_symbol(name: &str) -> Option<Symbol> {
    Some(match name {
        "Downloads" => Symbol::ArrowDown,
        "Music" => Symbol::Music,
        "Videos" => Symbol::Play,
        "Pictures" => Symbol::Image,
        "Documents" => Symbol::Document,
        "Desktop" => Symbol::Monitor,
        _ => return None,
    })
}

/// Leave useful space for the address even in the minimum-sized window.
pub fn toolbar_fields(width: f32, file_actions: bool) -> (f32, f32, f32, f32) {
    if !file_actions {return (172.0,width-468.0,width-288.0,232.0);}
    let search_width = (width-720.0+112.0).clamp(112.0,232.0);
    let search_x = width-search_width-56.0;
    (276.0,(search_x-284.0).max(1.0),search_x,search_width)
}

#[cfg(test)]
mod toolbar_tests {
    use super::*;
    #[test]
    fn new_folder_editor_is_drawn_in_grid_and_list() {
        let fonts = Fonts::load(None);
        let palette = AppPalette::load();
        let cwd = std::path::Path::new("/lumen-ui-draft-test");
        let edit = Edit::new_folder(cwd);
        let entries = vec![edit.pending_folder().unwrap()];
        let selected = [0].into();
        for mode in [ViewMode::Grid, ViewMode::List] {
            let mut view = View {
                width: 900.0, height: 600.0, palette: &palette, fonts: &fonts,
                cwd, entries: &entries, selected: &selected, mode, tile: 112.0,
                scroll: 0.0, sort: SortBy::Name, side: &[], hover: None,
                edit: Some(&edit), can_back: false, can_forward: false,
                file_actions: true, can_paste: false, path_selected: false,
                menu: None, status: "",
            };
            let (x, y, w, h) = view.item_rect(0);
            assert_eq!(view.hit(x + w / 2.0, y + h / 2.0), Some(Hit::Item(0)));
            let mut editing = Canvas::new(900.0, 600.0, 1.0);
            view.draw(&mut editing, &|_| None);
            view.edit = None;
            let mut normal = Canvas::new(900.0, 600.0, 1.0);
            view.draw(&mut normal, &|_| None);
            // The draft must use the inline editor, not the ordinary folder label.
            assert_ne!(editing.pixmap.data(), normal.pixmap.data());
        }
    }

    #[test]
    fn address_and_search_do_not_overlap_toolbar_at_supported_sizes() {
        for width in [560.0,720.0,1100.0,1920.0] {
            let (path_x,path_width,search_x,search_width) = toolbar_fields(width, true);
            assert!(path_x>=268.0 && path_width>=100.0);
            assert!(path_x+path_width+8.0<=search_x);
            assert!(search_x+search_width<=width-56.0);
        }
    }
}
