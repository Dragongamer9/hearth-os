//! Lumen Notepad: a simple plain text editor with word wrap, undo, and
//! protection against losing unsaved work. `lumen-notepad [FILE]`.

mod buffer;

use buffer::{Buffer, Kind};
use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Ctx, Editor, Fonts, KeyEvent, Keysym, Pointer, Weight};
use std::{borrow::Cow, collections::HashMap, ops::Range, os::unix::{ffi::{OsStrExt, OsStringExt}}, path::{Path, PathBuf}, process::Command, sync::Arc, time::{Duration, Instant}};

const SIZE: f32 = 14.0;
const LINE: f32 = 22.0;
const TOP: f32 = 52.0;
const STATUS: f32 = 28.0;
const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 8.0;
const SCROLLBAR: f32 = 12.0;
const TAB: &str = "    ";
const MAX_FILE: u64 = 4 * 1024 * 1024;

/// What to do once any unsaved work has been dealt with.
#[derive(Clone, Copy, PartialEq)]
enum After { Stay, New, Open, Close }

/// Replaces the toolbar while the app needs an answer.
enum Prompt {
    None,
    Unsaved(After),
    SaveAs { field: Editor, then: After },
    Replace { path: PathBuf, then: After },
}

#[derive(Clone, Copy, PartialEq)]
enum Hit { New, Open, Save, SaveAs, Accept, DontSave, Cancel, Browse }

#[derive(Clone, Copy, PartialEq)]
enum Drag { None, Select, Scrollbar(f32) }

struct Button { x: f32, w: f32, hit: Hit, label: &'static str, primary: bool }

struct Notepad {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    buffer: Buffer,
    path: Option<PathBuf>,
    saved: String,
    modified: bool,
    crlf: bool,
    bom: bool,
    rows: Vec<Range<usize>>,
    rows_width: f32,
    rows_stale: bool,
    advances: HashMap<char, f32>,
    scroll: f32,
    /// Keeps the column steady while moving through shorter lines.
    desired_x: Option<f32>,
    prompt: Prompt,
    picking: bool,
    hover: Option<Hit>,
    drag: Drag,
    last_click: Option<(Instant, usize)>,
    message: Option<(String, bool)>,
    initial: Option<PathBuf>,
}

fn display(text: &str) -> Cow<'_, str> {
    if text.contains('\t') { Cow::Owned(text.replace('\t', TAB)) } else { Cow::Borrowed(text) }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

fn documents() -> PathBuf {
    let dir = home().join("Documents");
    if dir.is_dir() { dir } else { home() }
}

fn expand(text: &str) -> PathBuf {
    let text = text.trim();
    if text == "~" { return home(); }
    if let Some(rest) = text.strip_prefix("~/") { return home().join(rest); }
    documents().join(text)
}

/// Runs the system file chooser; blocks, so call it off the UI thread.
fn pick(title: &str, accept: &str, directory: bool, folder: &Path) -> Result<Option<PathBuf>, String> {
    let filters = if directory {
        serde_json::json!([])
    } else {
        serde_json::json!([["Text files", [[1, "text/*"]]], ["All files", [[0, "*"]]]])
    };
    let request = serde_json::json!({
        "title": title, "accept_label": accept, "multiple": false, "directory": directory,
        "folder": folder.as_os_str().as_bytes(), "filters": filters, "filter": 0,
    });
    let output = Command::new("lumen-picker").arg("--request").arg(request.to_string()).output()
        .map_err(|e| format!("Could not open the file chooser: {e}"))?;
    if !output.status.success() { return Ok(None); }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let Some(bytes) = value["paths"].get(0).and_then(|p| p.as_array()) else { return Ok(None) };
    let bytes: Option<Vec<u8>> = bytes.iter().map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok())).collect();
    Ok(Some(PathBuf::from(std::ffi::OsString::from_vec(bytes.ok_or("Invalid filename")?))))
}

fn text_max(w: f32) -> f32 { (w - PAD_X * 2.0 - SCROLLBAR).max(40.0) }
fn view_h(h: f32) -> f32 { (h - TOP - STATUS).max(LINE) }

impl Notepad {
    fn new(initial: Option<PathBuf>) -> Self {
        Self {
            palette: AppPalette::load(), fonts: lumen_app::fonts(), buffer: Buffer::new(String::new()), path: None,
            saved: String::new(), modified: false, crlf: false, bom: false, rows: vec![0..0], rows_width: 0.0,
            rows_stale: true, advances: HashMap::new(), scroll: 0.0, desired_x: None, prompt: Prompt::None,
            picking: false, hover: None, drag: Drag::None, last_click: None, message: None, initial,
        }
    }

    fn doc_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| "Untitled".into(), |n| n.to_string_lossy().into_owned())
    }

    fn window_title(&self) -> String {
        format!("{}{} - Notepad", if self.modified { "*" } else { "" }, self.doc_name())
    }

    // Layout.

    fn sync(&mut self, w: f32) {
        let max = text_max(w);
        if !self.rows_stale && (self.rows_width - max).abs() < 0.5 { return; }
        let Self { advances, fonts, buffer, .. } = self;
        let measure = |s: &str| Canvas::text_width(fonts, s, SIZE, Weight::Regular);
        let rows = buffer::wrap(&buffer.text, max, |ch| {
            *advances.entry(ch).or_insert_with(|| if ch == '\t' { measure(TAB) } else { measure(ch.encode_utf8(&mut [0; 4])) })
        });
        self.rows = rows;
        self.rows_width = max;
        self.rows_stale = false;
    }

    fn row_of(&self, pos: usize) -> usize {
        self.rows.partition_point(|r| r.start <= pos).saturating_sub(1)
    }

    fn width_of(&self, text: &str) -> f32 {
        Canvas::text_width(&self.fonts, &display(text), SIZE, Weight::Regular)
    }

    fn caret_x(&self, pos: usize) -> f32 {
        self.width_of(&self.buffer.text[self.rows[self.row_of(pos)].start..pos])
    }

    /// The position a wrapped row can show its caret at last: its very end is
    /// the start of the next row.
    fn row_end(&self, row: usize) -> usize {
        let r = &self.rows[row];
        let soft = self.rows.get(row + 1).is_some_and(|next| next.start == r.end);
        if soft { buffer::prev_char(&self.buffer.text, r.end).max(r.start) } else { r.end }
    }

    fn offset_at(&self, row: usize, x: f32) -> usize {
        let r = self.rows[row].clone();
        let line = &self.buffer.text[r.clone()];
        let (mut best, mut best_distance) = (r.start, x.abs());
        for (i, ch) in line.char_indices() {
            let end = i + ch.len_utf8();
            let width = self.width_of(&line[..end]);
            if (width - x).abs() < best_distance {
                best = r.start + end;
                best_distance = (width - x).abs();
            }
            if width > x { break; }
        }
        best.min(self.row_end(row))
    }

    fn max_scroll(&self, h: f32) -> f32 {
        (self.rows.len() as f32 * LINE + PAD_Y * 2.0 - view_h(h)).max(0.0)
    }

    fn set_scroll(&mut self, value: f32, h: f32) {
        self.scroll = value.clamp(0.0, self.max_scroll(h));
    }

    fn reveal(&mut self, ctx: &mut Ctx<Self>) {
        self.sync(ctx.width);
        let top = self.row_of(self.buffer.cursor) as f32 * LINE;
        let bottom = top + LINE + PAD_Y * 2.0;
        let mut scroll = self.scroll;
        if top < scroll { scroll = top; }
        if bottom > scroll + view_h(ctx.height) { scroll = bottom - view_h(ctx.height); }
        self.set_scroll(scroll, ctx.height);
        ctx.redraw();
    }

    fn thumb(&self, h: f32) -> Option<(f32, f32)> {
        let max = self.max_scroll(h);
        if max <= 0.0 { return None; }
        let view = view_h(h);
        let thumb = (view * view / (view + max)).max(32.0);
        Some((TOP + self.scroll / max * (view - thumb), thumb))
    }

    fn drag_scrollbar(&mut self, y: f32, grab: f32, h: f32) {
        let Some((_, thumb)) = self.thumb(h) else { return };
        let room = (view_h(h) - thumb).max(1.0);
        self.set_scroll((y - grab - TOP) / room * self.max_scroll(h), h);
    }

    fn pointer_pos(&self, x: f32, y: f32) -> usize {
        let row = ((y - TOP + self.scroll - PAD_Y) / LINE).floor().clamp(0.0, (self.rows.len() - 1) as f32) as usize;
        self.offset_at(row, x - PAD_X)
    }

    fn buttons(&self, w: f32) -> Vec<Button> {
        let width = |label: &str| Canvas::text_width(&self.fonts, label, 13.0, Weight::Medium) + 28.0;
        let items: &[(Hit, &'static str, bool)] = match self.prompt {
            Prompt::None => {
                let mut x = 8.0;
                return [(Hit::New, "New"), (Hit::Open, "Open"), (Hit::Save, "Save"), (Hit::SaveAs, "Save as")].into_iter().map(|(hit, label)| {
                    let w = width(label);
                    let button = Button { x, w, hit, label, primary: false };
                    x += w + 4.0;
                    button
                }).collect();
            }
            Prompt::Unsaved(_) => &[(Hit::Cancel, "Cancel", false), (Hit::DontSave, "Don't save", false), (Hit::Accept, "Save", true)],
            Prompt::SaveAs { .. } => &[(Hit::Cancel, "Cancel", false), (Hit::Accept, "Save", true), (Hit::Browse, "Browse", false)],
            Prompt::Replace { .. } => &[(Hit::Cancel, "Cancel", false), (Hit::Accept, "Replace", true)],
        };
        let mut right = w - 10.0;
        items.iter().map(|&(hit, label, primary)| {
            let w = width(label);
            right -= w;
            let button = Button { x: right, w, hit, label, primary };
            right -= 6.0;
            button
        }).collect()
    }

    fn hit(&self, x: f32, y: f32, w: f32) -> Option<Hit> {
        if !(10.0..42.0).contains(&y) { return None; }
        self.buttons(w).into_iter().find(|b| x >= b.x && x < b.x + b.w).map(|b| b.hit)
    }

    // Editing.

    fn changed(&mut self, ctx: &mut Ctx<Self>) {
        self.rows_stale = true;
        self.modified = self.buffer.text != self.saved;
        self.message = None;
        self.desired_x = None;
        self.reveal(ctx);
        ctx.set_title(self.window_title());
    }

    fn move_caret(&mut self, key: Keysym, ctrl: bool, shift: bool, ctx: &mut Ctx<Self>) {
        self.sync(ctx.width);
        let pos = self.buffer.cursor;
        let row = self.row_of(pos);
        let page = ((view_h(ctx.height) / LINE) as isize - 1).max(1);
        let vertical = match key {
            Keysym::Up => Some(-1),
            Keysym::Down => Some(1),
            Keysym::Page_Up => Some(-page),
            Keysym::Page_Down => Some(page),
            _ => None,
        };
        let target = if let Some(delta) = vertical {
            let x = self.desired_x.unwrap_or_else(|| self.caret_x(pos));
            self.desired_x = Some(x);
            let wanted = row as isize + delta;
            if wanted < 0 { 0 } else if wanted as usize >= self.rows.len() { self.buffer.text.len() } else { self.offset_at(wanted as usize, x) }
        } else {
            self.desired_x = None;
            let text = &self.buffer.text;
            let collapse = !shift && !ctrl && self.buffer.has_selection();
            match key {
                Keysym::Left if collapse => self.buffer.selection().start,
                Keysym::Right if collapse => self.buffer.selection().end,
                Keysym::Left if ctrl => buffer::prev_word(text, pos),
                Keysym::Right if ctrl => buffer::next_word(text, pos),
                Keysym::Left => buffer::prev_char(text, pos),
                Keysym::Right => buffer::next_char(text, pos),
                Keysym::Home if ctrl => 0,
                Keysym::End if ctrl => text.len(),
                Keysym::Home => self.rows[row].start,
                _ => self.row_end(row),
            }
        };
        self.buffer.set_cursor(target, shift);
        self.reveal(ctx);
    }

    // Files and prompts.

    fn load(&mut self, text: String, path: Option<PathBuf>, crlf: bool, bom: bool, ctx: &mut Ctx<Self>) {
        self.saved = text.clone();
        self.buffer = Buffer::new(text);
        self.path = path;
        self.crlf = crlf;
        self.bom = bom;
        self.scroll = 0.0;
        self.changed(ctx);
    }

    fn open(&mut self, path: PathBuf, ctx: &mut Ctx<Self>) {
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let read = (|| -> Result<buffer::Decoded, String> {
            let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
            if size > MAX_FILE { return Err("it's larger than 4 MB".into()); }
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            buffer::decode(bytes).map_err(str::to_string)
        })();
        match read {
            Ok(file) => self.load(file.text, Some(path), file.crlf, file.bom, ctx),
            Err(error) => {
                self.message = Some((format!("Could not open {name}: {error}"), true));
                ctx.redraw();
            }
        }
    }

    /// Runs `after` now, or asks first if that would lose changes.
    fn attempt(&mut self, after: After, ctx: &mut Ctx<Self>) {
        if self.modified { self.prompt = Prompt::Unsaved(after); ctx.redraw(); } else { self.proceed(after, ctx); }
    }

    fn proceed(&mut self, after: After, ctx: &mut Ctx<Self>) {
        match after {
            After::Stay => {}
            After::New => self.load(String::new(), None, false, false, ctx),
            After::Open => self.pick_open(ctx),
            After::Close => ctx.close(),
        }
    }

    fn start_folder(&self) -> PathBuf {
        self.path.as_ref().and_then(|p| p.parent()).map_or_else(documents, Path::to_path_buf)
    }

    fn pick_open(&mut self, ctx: &mut Ctx<Self>) {
        if self.picking { return; }
        self.picking = true;
        let (folder, sender) = (self.start_folder(), ctx.sender());
        std::thread::spawn(move || {
            let result = pick("Open file", "Open", false, &folder);
            let _ = sender.send(Box::new(move |app: &mut Notepad, ctx: &mut Ctx<Notepad>| {
                app.picking = false;
                match result {
                    Ok(Some(path)) => app.open(path, ctx),
                    Ok(None) => {}
                    Err(error) => app.message = Some((error, true)),
                }
                ctx.redraw();
            }));
        });
    }

    fn browse_folder(&mut self, ctx: &mut Ctx<Self>) {
        if self.picking { return; }
        self.picking = true;
        let (folder, sender) = (self.start_folder(), ctx.sender());
        std::thread::spawn(move || {
            let result = pick("Choose a folder", "Choose", true, &folder);
            let _ = sender.send(Box::new(move |app: &mut Notepad, ctx: &mut Ctx<Notepad>| {
                app.picking = false;
                match result {
                    Ok(Some(dir)) => {
                        if let Prompt::SaveAs { field, .. } = &mut app.prompt {
                            let name = expand(&field.text).file_name().map_or_else(|| "Untitled.txt".into(), |n| n.to_os_string());
                            *field = Editor::at_end(dir.join(name).to_string_lossy().into_owned());
                        }
                    }
                    Ok(None) => {}
                    Err(error) => app.message = Some((error, true)),
                }
                ctx.redraw();
            }));
        });
    }

    fn begin_save_as(&mut self, then: After, ctx: &mut Ctx<Self>) {
        let path = self.path.clone().unwrap_or_else(|| documents().join("Untitled.txt"));
        self.prompt = Prompt::SaveAs { field: Editor::at_end(path.to_string_lossy().into_owned()), then };
        ctx.redraw();
    }

    fn save(&mut self, then: After, ctx: &mut Ctx<Self>) {
        match self.path.clone() {
            Some(path) => self.write_to(path, then, ctx),
            None => self.begin_save_as(then, ctx),
        }
    }

    fn write_to(&mut self, path: PathBuf, then: After, ctx: &mut Ctx<Self>) {
        self.prompt = Prompt::None;
        let data = buffer::encode(&self.buffer.text, self.crlf, self.bom);
        match buffer::write_atomic(&path, &data) {
            Ok(()) => {
                self.saved = self.buffer.text.clone();
                self.modified = false;
                self.path = Some(path);
                self.message = Some(("Saved".into(), false));
                ctx.set_title(self.window_title());
                ctx.redraw();
                self.proceed(then, ctx);
            }
            Err(error) => {
                // Stay open with the path ready to correct, so nothing is lost.
                self.message = Some((format!("Could not save: {error}"), true));
                self.prompt = Prompt::SaveAs { field: Editor::at_end(path.to_string_lossy().into_owned()), then };
                ctx.redraw();
            }
        }
    }

    fn accept_prompt(&mut self, ctx: &mut Ctx<Self>) {
        match std::mem::replace(&mut self.prompt, Prompt::None) {
            Prompt::None => {}
            Prompt::Unsaved(then) => self.save(then, ctx),
            Prompt::Replace { path, then } => self.write_to(path, then, ctx),
            Prompt::SaveAs { field, then } => {
                let path = expand(&field.text);
                if field.text.trim().is_empty() || path.is_dir() {
                    self.message = Some(("Enter a file name".into(), true));
                    self.prompt = Prompt::SaveAs { field, then };
                } else if path.exists() && self.path.as_ref() != Some(&path) {
                    self.prompt = Prompt::Replace { path, then };
                } else {
                    self.write_to(path, then, ctx);
                }
            }
        }
        ctx.redraw();
    }

    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        match hit {
            Hit::New => self.attempt(After::New, ctx),
            Hit::Open => self.attempt(After::Open, ctx),
            Hit::Save => self.save(After::Stay, ctx),
            Hit::SaveAs => self.begin_save_as(After::Stay, ctx),
            Hit::Accept => self.accept_prompt(ctx),
            Hit::Browse => self.browse_folder(ctx),
            Hit::Cancel => self.prompt = Prompt::None,
            Hit::DontSave => {
                if let Prompt::Unsaved(then) = std::mem::replace(&mut self.prompt, Prompt::None) {
                    self.proceed(then, ctx);
                }
            }
        }
        ctx.redraw();
    }

    fn prompt_key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        let m = ctx.modifiers;
        match e.keysym {
            Keysym::Escape => self.prompt = Prompt::None,
            Keysym::Return | Keysym::KP_Enter => self.accept_prompt(ctx),
            key => {
                if let Prompt::SaveAs { field, .. } = &mut self.prompt {
                    match key {
                        Keysym::c | Keysym::C if m.ctrl => ctx.copy_text(field.selected_text().to_string()),
                        Keysym::x | Keysym::X if m.ctrl => { ctx.copy_text(field.selected_text().to_string()); field.insert(""); }
                        Keysym::v | Keysym::V if m.ctrl => ctx.request_paste(),
                        Keysym::a | Keysym::A | Keysym::BackSpace | Keysym::Delete | Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End if m.ctrl || !matches!(key, Keysym::a | Keysym::A) => field.key(key, m.ctrl, m.shift),
                        _ if !m.ctrl => if let Some(text) = e.utf8.as_deref() { field.insert(text) },
                        _ => {}
                    }
                }
            }
        }
        ctx.redraw();
    }
}

impl App for Notepad {
    fn palette_changed(&mut self, palette: AppPalette) { self.palette = palette; }
    fn app_id(&self) -> &'static str { "lumen-notepad" }
    fn title(&self) -> String { self.window_title() }
    fn initial_size(&self) -> (u32, u32) { (760, 560) }
    fn min_size(&self) -> (u32, u32) { (420, 240) }

    fn started(&mut self, ctx: &mut Ctx<Self>) {
        let Some(path) = self.initial.take() else { return };
        let path = std::path::absolute(&path).unwrap_or(path);
        if path.exists() {
            self.open(path, ctx);
        } else {
            self.path = Some(path);
            self.message = Some(("New file".into(), false));
            ctx.set_title(self.window_title());
        }
    }

    fn close_requested(&mut self, ctx: &mut Ctx<Self>) -> bool {
        if !self.modified { return true; }
        self.prompt = Prompt::Unsaved(After::Close);
        ctx.redraw();
        false
    }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        self.sync(ctx.width);
        let (w, h) = (ctx.width, ctx.height);
        self.set_scroll(self.scroll, h);
        let p = self.palette.clone();
        let fonts = self.fonts.clone();
        let f = &*fonts;
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);

        // Text. Bars are drawn afterwards and cover partly scrolled rows.
        let selection = self.buffer.selection();
        let caret_row = self.row_of(self.buffer.cursor);
        let first = (((self.scroll - PAD_Y) / LINE).floor().max(0.0)) as usize;
        let last = ((((self.scroll + view_h(h)) / LINE).ceil() as usize) + 1).min(self.rows.len());
        for row in first..last {
            let r = self.rows[row].clone();
            let y = TOP + PAD_Y - self.scroll + row as f32 * LINE;
            let mid = y + LINE / 2.0;
            let text = &self.buffer.text;
            let (a, b) = (selection.start.clamp(r.start, r.end), selection.end.clamp(r.start, r.end));
            let (before, chosen, after) = (&text[r.start..a], &text[a..b], &text[b..r.end]);
            let x1 = PAD_X + self.width_of(before);
            let x2 = x1 + self.width_of(chosen);
            if a < b { c.rounded_rect(x1, y, x2 - x1, LINE, 0.0, p.secondary_container); }
            c.text(f, &display(before), PAD_X, mid, SIZE, Weight::Regular, Align::Start, p.on_surface);
            c.text(f, &display(chosen), x1, mid, SIZE, Weight::Regular, Align::Start, p.on_secondary_container);
            c.text(f, &display(after), x2, mid, SIZE, Weight::Regular, Align::Start, p.on_surface);
            if row == caret_row && matches!(self.prompt, Prompt::None) {
                c.rounded_rect(PAD_X + self.caret_x(self.buffer.cursor) - 0.75, y + 2.0, 1.5, LINE - 4.0, 0.0, p.primary);
            }
        }
        if let Some((y, thumb)) = self.thumb(h) {
            let active = matches!(self.drag, Drag::Scrollbar(_));
            c.rounded_rect(w - 9.0, y + 2.0, 6.0, thumb - 4.0, 3.0, p.on_surface.with_alpha(if active { 0.5 } else { 0.3 }));
        }

        // Toolbar, or the question that replaces it.
        c.rounded_rect(0.0, 0.0, w, TOP, 0.0, p.surface_container_low);
        c.rounded_rect(0.0, TOP - 1.0, w, 1.0, 0.0, p.outline_variant);
        let buttons = self.buttons(w);
        let left = buttons.iter().map(|b| b.x).fold(w, f32::min);
        match &self.prompt {
            Prompt::None => {}
            Prompt::SaveAs { field, .. } => field.draw(c, f, &p, 10.0, (left - 18.0).max(40.0)),
            Prompt::Unsaved(_) | Prompt::Replace { .. } => {
                let question = if let Prompt::Replace { path, .. } = &self.prompt {
                    format!("Replace {}?", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()))
                } else {
                    format!("Save changes to {}?", self.doc_name())
                };
                let question = Canvas::ellipsize(f, &question, 13.0, Weight::Medium, (left - 30.0).max(0.0));
                c.text(f, &question, 16.0, 26.0, 13.0, Weight::Medium, Align::Start, p.on_surface);
            }
        }
        for b in &buttons {
            let hovered = self.hover == Some(b.hit);
            let (bg, fg) = if b.primary { p.accent_fill() } else { (p.surface_container_high.with_alpha(if hovered { 1.0 } else { 0.0 }), p.on_surface) };
            let bg = if b.primary && hovered { bg.layer(fg, 0.1) } else { bg };
            c.rounded_rect(b.x, 10.0, b.w, 32.0, 16.0, bg);
            c.text(f, b.label, b.x + b.w / 2.0, 26.0, 13.0, Weight::Medium, Align::Center, fg);
        }

        // Status bar.
        let status_y = h - STATUS;
        c.rounded_rect(0.0, status_y, w, STATUS, 0.0, p.surface_container_low);
        c.rounded_rect(0.0, status_y, w, 1.0, 0.0, p.outline_variant);
        let mid = status_y + STATUS / 2.0;
        let text = &self.buffer.text;
        let before = &text[..self.buffer.cursor];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let position = format!("Ln {}, Col {}", before.matches('\n').count() + 1, before[line_start..].chars().count() + 1);
        c.text(f, &position, 16.0, mid, 12.0, Weight::Regular, Align::Start, p.on_surface_variant);
        let count = text.chars().count();
        let count = format!("{count} character{}", if count == 1 { "" } else { "s" });
        let count_w = c.text(f, &count, w - 16.0, mid, 12.0, Weight::Regular, Align::End, p.on_surface_variant);
        if let Some((message, error)) = &self.message {
            let x = 16.0 + Canvas::text_width(f, &position, 12.0, Weight::Regular) + 20.0;
            let shown = Canvas::ellipsize(f, message, 12.0, Weight::Regular, (w - x - count_w - 36.0).max(0.0));
            c.text(f, &shown, x, mid, 12.0, Weight::Regular, Align::Start, if *error { p.error } else { p.on_surface_variant });
        }
    }

    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        if !matches!(self.prompt, Prompt::None) { return self.prompt_key(e, ctx); }
        let (ctrl, shift) = (ctx.modifiers.ctrl, ctx.modifiers.shift);
        match e.keysym {
            Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down | Keysym::Home | Keysym::End | Keysym::Page_Up | Keysym::Page_Down => self.move_caret(e.keysym, ctrl, shift, ctx),
            Keysym::BackSpace => { self.buffer.backspace(ctrl); self.changed(ctx); }
            Keysym::Delete => { self.buffer.delete_forward(ctrl); self.changed(ctx); }
            Keysym::Return | Keysym::KP_Enter if !ctrl => { self.buffer.replace_selection("\n", Kind::Other); self.changed(ctx); }
            Keysym::Tab if !ctrl => { self.buffer.replace_selection("\t", Kind::Other); self.changed(ctx); }
            Keysym::n | Keysym::N if ctrl => self.attempt(After::New, ctx),
            Keysym::o | Keysym::O if ctrl => self.attempt(After::Open, ctx),
            Keysym::s | Keysym::S if ctrl && shift => self.begin_save_as(After::Stay, ctx),
            Keysym::s | Keysym::S if ctrl => self.save(After::Stay, ctx),
            Keysym::a | Keysym::A if ctrl => { self.buffer.select(0..self.buffer.text.len()); ctx.redraw(); }
            Keysym::c | Keysym::C if ctrl => if self.buffer.has_selection() { ctx.copy_text(self.buffer.selected().to_string()) },
            Keysym::x | Keysym::X if ctrl => if self.buffer.has_selection() {
                ctx.copy_text(self.buffer.selected().to_string());
                self.buffer.replace_selection("", Kind::Other);
                self.changed(ctx);
            },
            Keysym::v | Keysym::V if ctrl => ctx.request_paste(),
            Keysym::z | Keysym::Z if ctrl => {
                let done = if shift { self.buffer.redo() } else { self.buffer.undo() };
                if done { self.changed(ctx); }
            }
            Keysym::y | Keysym::Y if ctrl => if self.buffer.redo() { self.changed(ctx) },
            _ if ctrl || ctx.modifiers.alt => {}
            _ => if let Some(text) = e.utf8.as_deref() && !text.is_empty() && !text.chars().any(char::is_control) {
                self.buffer.replace_selection(text, Kind::Typing);
                self.changed(ctx);
            },
        }
    }

    fn pointer(&mut self, ev: Pointer, ctx: &mut Ctx<Self>) {
        let (w, h) = (ctx.width, ctx.height);
        match ev {
            Pointer::Motion { x, y } => match self.drag {
                Drag::Select => {
                    self.buffer.set_cursor(self.pointer_pos(x, y), true);
                    self.reveal(ctx);
                }
                Drag::Scrollbar(grab) => {
                    self.drag_scrollbar(y, grab, h);
                    ctx.redraw();
                }
                Drag::None => {
                    let hover = self.hit(x, y, w);
                    if hover != self.hover {
                        self.hover = hover;
                        ctx.redraw();
                    }
                }
            },
            Pointer::Leave => {
                self.hover = None;
                ctx.redraw();
            }
            Pointer::Press { x, y, button: BTN_LEFT } => {
                if y < TOP {
                    if let Some(hit) = self.hit(x, y, w) { self.activate(hit, ctx); }
                    return;
                }
                if !matches!(self.prompt, Prompt::None) || y >= h - STATUS { return; }
                self.sync(w);
                if x >= w - SCROLLBAR && let Some((thumb_y, thumb)) = self.thumb(h) {
                    let grab = if (thumb_y..thumb_y + thumb).contains(&y) { y - thumb_y } else { thumb / 2.0 };
                    self.drag = Drag::Scrollbar(grab);
                    self.drag_scrollbar(y, grab, h);
                    ctx.redraw();
                    return;
                }
                let pos = self.pointer_pos(x, y);
                let double = self.last_click.is_some_and(|(at, last)| last == pos && at.elapsed() < Duration::from_millis(400));
                self.desired_x = None;
                if double {
                    self.buffer.select(buffer::word_at(&self.buffer.text, pos));
                    self.last_click = None;
                } else {
                    self.buffer.set_cursor(pos, ctx.modifiers.shift);
                    self.drag = Drag::Select;
                    self.last_click = Some((Instant::now(), pos));
                }
                ctx.redraw();
            }
            Pointer::Release { .. } => {
                self.drag = Drag::None;
                ctx.redraw();
            }
            Pointer::Scroll { dy, discrete, .. } => {
                let delta = if discrete != 0 { discrete as f32 * LINE * 3.0 } else { dy };
                self.sync(w);
                self.set_scroll(self.scroll + delta, h);
                ctx.redraw();
            }
            _ => {}
        }
    }

    fn paste(&mut self, text: String, ctx: &mut Ctx<Self>) {
        if let Prompt::SaveAs { field, .. } = &mut self.prompt {
            field.insert(&text);
            ctx.redraw();
        } else if matches!(self.prompt, Prompt::None) {
            self.buffer.replace_selection(&buffer::clean_paste(&text), Kind::Other);
            self.changed(ctx);
        }
    }
}

fn main() {
    lumen_app::run(Notepad::new(std::env::args_os().nth(1).map(PathBuf::from)));
}
