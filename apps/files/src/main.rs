//! Lumen Files: a fast file manager with thumbnails for nearly every media type.

mod kind;
mod model;
mod preferences;
mod thumbs;
mod ui;

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::File,
    io::{Read, Write},
    os::{fd::OwnedFd, unix::fs::PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use lumen_ui::{
    canvas::{Canvas, Fonts, Symbol},
    palette::AppPalette,
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    data_device_manager::{
        DataDeviceManagerState, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
    },
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            EventLoop, LoopHandle, PostAction, channel,
            timer::{TimeoutAction, Timer},
        },
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, QueueHandle,
            globals::registry_queue_init,
            protocol::{
                wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource,
                wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
            },
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use tiny_skia::Pixmap;

use crate::{
    kind::Kind,
    model::{AppEntry, Entry, SortBy},
    thumbs::{Job, ThumbResult, Thumbnailer, bucket},
    ui::{Edit, Field, Hit, Menu, SideItem, View, ViewMode},
};

const APP_ID: &str = "lumen-files";

#[derive(Debug, Clone, PartialEq)]
pub enum MenuCmd {
    Open,
    OpenWith(usize),
    Cut,
    Copy,
    Paste,
    Rename,
    Trash,
    EmptyTrash,
    ConfirmDelete(Vec<PathBuf>),
    CancelDelete,
    NewFolder,
    CopyPath,
    ToggleHidden,
    OpenTerminal,
    ExtractHere,
    Compress(&'static str),
}

struct App {
    registry: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    shm: Shm,
    data_devices: DataDeviceManagerState,
    data_device: Option<DataDevice>,
    copy_source: Option<(CopyPasteSource, Vec<PathBuf>, bool)>,
    pool: SlotPool,
    window: Window,
    loop_handle: LoopHandle<'static, App>,
    use_abgr: bool,

    palette: AppPalette,
    fonts: Arc<Fonts>,
    apps: Vec<AppEntry>,
    side: Vec<SideItem>,

    cwd: PathBuf,
    all: Vec<Entry>,
    entries: Vec<Entry>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
    mode: ViewMode,
    tile: f32,
    scroll: f32,
    sort: SortBy,
    show_hidden: bool,
    edit: Option<Edit>,
    path_selected: bool,
    menu: Option<Menu>,
    hover: Option<Hit>,
    status: String,
    clipboard: Option<(Vec<PathBuf>, bool)>,
    dir_mtime: Option<std::time::SystemTime>,

    thumbnailer: Thumbnailer,
    thumbs: HashMap<(PathBuf, u64, u32), Option<Pixmap>>,
    requested: HashSet<(PathBuf, u64, u32)>,

    width: u32,
    height: u32,
    scale: lumen_app::SurfaceScale,
    configured: bool,
    dirty: bool,
    frame_pending: bool,
    exit: bool,

    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    modifiers: Modifiers,
    last_serial: u32,
    pointer_pos: (f64, f64),
    last_click: Option<(usize, Instant)>,
}

impl App {
    fn view(&self) -> View<'_> {
        View {
            width: self.width as f32,
            height: self.height as f32,
            palette: &self.palette,
            fonts: &self.fonts,
            cwd: &self.cwd,
            entries: &self.entries,
            selected: &self.selected,
            mode: self.mode,
            tile: self.tile,
            scroll: self.scroll,
            sort: self.sort,
            side: &self.side,
            hover: self.hover.as_ref(),
            edit: self.edit.as_ref(),
            can_back: !self.back.is_empty(),
            can_forward: !self.forward.is_empty(),
            file_actions: true,
            can_paste: !self.in_trash_tree() && (self.clipboard.is_some() || self.data_device.as_ref().and_then(|d| d.data().selection_offer()).is_some_and(|o|o.with_mime_types(|m|m.iter().any(|t|t=="text/uri-list")))),
            path_selected: self.path_selected,
            menu: self.menu.as_ref(),
            status: &self.status,
        }
    }

    fn thumb_px(&self) -> u32 {
        let logical = match self.mode {
            ViewMode::Grid => self.tile,
            ViewMode::List => 24.0,
        };
        bucket((logical * self.scale.factor() as f32) as u32).1
    }

    fn reload(&mut self) {
        let keep: HashSet<PathBuf> = self.selected.iter().filter_map(|&i| self.entries.get(i)).map(|e| e.path.clone()).collect();
        match model::list(&self.cwd, self.show_hidden, self.sort) {
            Ok(list) => self.all = list,
            Err(err) => {
                self.all.clear();
                self.status = format!("Can't open {}: {err}", self.cwd.display());
            }
        }
        self.dir_mtime = std::fs::metadata(&self.cwd).and_then(|m| m.modified()).ok();
        self.apply_filter();
        self.selected = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| keep.contains(&e.path))
            .map(|(i, _)| i)
            .collect();
        self.update_status();
        self.dirty = true;
    }

    /// Filters by the search box's text after it changes, and selects the first match.
    fn sync_search(&mut self) {
        self.dirty = true;
        let Some(edit) = self.edit.as_mut() else { return };
        let Some(search) = &edit.search else { return };
        if edit.text == search.text { return; }
        edit.text.clone_from(&search.text);
        self.apply_filter();
        self.selected.clear();
        if !self.entries.is_empty() {
            self.selected.insert(0);
            self.anchor = Some(0);
        }
        self.update_status();
    }

    fn apply_filter(&mut self) {
        let query = match &self.edit {
            Some(Edit { field: Field::Search, text, .. }) if !text.is_empty() => Some(text.to_lowercase()),
            _ => None,
        };
        self.entries = match query {
            Some(q) => self.all.iter().filter(|e| e.name.to_lowercase().contains(&q)).cloned().collect(),
            None => self.all.clone(),
        };
        if let Some(pending) = self.edit.as_ref().and_then(Edit::pending_folder) {
            self.entries.push(pending);
        }
        self.selected.retain(|&i| i < self.entries.len());
        self.clamp_scroll();
    }

    fn update_status(&mut self) {
        let n = self.entries.len();
        let mut s = format!("{n} item{}", if n == 1 { "" } else { "s" });
        if !self.selected.is_empty() {
            let size: u64 = self.selected.iter().filter_map(|&i| self.entries.get(i)).filter(|e| !e.is_dir).map(|e| e.size).sum();
            s.push_str(&format!("   ·   {} selected", self.selected.len()));
            if size > 0 {
                s.push_str(&format!("   {}", model::human_size(size)));
            }
        }
        if let Some((paths, cut)) = &self.clipboard {
            s.push_str(&format!("   ·   {} {} on clipboard", paths.len(), if *cut { "cut" } else { "copied" }));
        }
        self.status = s;
    }

    fn navigate(&mut self, path: PathBuf, record: bool) {
        if !path.is_dir() {
            self.status = format!("{} is not a folder", path.display());
            self.dirty = true;
            return;
        }
        if record && path != self.cwd {
            self.back.push(self.cwd.clone());
            self.forward.clear();
        }
        self.cwd = path;
        self.selected.clear();
        self.anchor = None;
        self.scroll = 0.0;
        self.edit = None;
        self.menu = None;
        let title = self.cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "File System".into());
        self.window.set_title(format!("{title} — Files"));
        self.reload();
    }

    fn go_back(&mut self) {
        if let Some(p) = self.back.pop() {
            self.forward.push(self.cwd.clone());
            self.navigate(p, false);
        }
    }

    fn go_forward(&mut self) {
        if let Some(p) = self.forward.pop() {
            self.back.push(self.cwd.clone());
            self.navigate(p, false);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.cwd.parent().map(Path::to_path_buf) {
            let from = self.cwd.clone();
            self.navigate(parent, true);
            // Select the folder we came from, like Explorer.
            if let Some(i) = self.entries.iter().position(|e| e.path == from) {
                self.selected.insert(i);
                self.anchor = Some(i);
                self.ensure_visible(i);
            }
        }
    }

    fn clamp_scroll(&mut self) {
        let v = self.view();
        let (_, _, _, ch) = v.content_rect();
        let max = (v.content_height() - ch).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }

    fn ensure_visible(&mut self, i: usize) {
        let v = self.view();
        let (_, cy, _, ch) = v.content_rect();
        let (_, y, _, h) = v.item_rect(i);
        let top = if self.mode == ViewMode::List { cy + ui::HEADER_H } else { cy };
        if y < top {
            self.scroll -= top - y + 8.0;
        } else if y + h > cy + ch {
            self.scroll += y + h - (cy + ch) + 8.0;
        }
        self.clamp_scroll();
    }

    fn open_entry(&mut self, i: usize) {
        let Some(e) = self.entries.get(i).cloned() else { return };
        if e.is_dir {
            self.navigate(e.path, true);
            return;
        }
        if e.kind == Kind::Archive
            && let Some(archives) = sibling_binary("lumen-archives")
        {
            model::spawn(&format!("{} {}", model::shell_quote(&archives), model::shell_quote(&e.path.to_string_lossy())));
            return;
        }
        // Executable AppImages and binaries are applications in their own right.
        // Run them directly instead of sending them through MIME association
        // lookup. Desktop launchers and Flatpak references still use handlers.
        let executable = e
            .path
            .metadata()
            .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false);
        let extension = kind::ext(&e.path);
        if e.kind == Kind::Executable
            && executable
            && !matches!(extension.as_str(), "desktop" | "flatpakref")
        {
            model::spawn(&model::shell_quote(&e.path.to_string_lossy()));
            return;
        }
        let mime = kind::mime(&e.path, e.kind);
        // A default chosen in Settings wins over Lumen's own apps below.
        if let Some(app) = model::chosen_default(&self.apps, &mime) {
            model::launch(&app, &e.path);
            return;
        }
        if e.kind == Kind::Video
            && let Some(player) = sibling_binary("lumen-videos")
        {
            model::spawn(&format!("{} {}", model::shell_quote(&player), model::shell_quote(&e.path.to_string_lossy())));
            return;
        }
        if e.kind == Kind::Audio
            && let Some(player) = sibling_binary("lumen-music")
        {
            model::spawn(&format!("{} {}", model::shell_quote(&player), model::shell_quote(&e.path.to_string_lossy())));
            return;
        }
        // Lumen's own viewer handles images and PDFs when installed.
        if matches!(e.kind, Kind::Image | Kind::Svg | Kind::Pdf)
            && let Some(viewer) = sibling_binary("lumen-viewer")
        {
            model::spawn(&format!("{} {}", model::shell_quote(&viewer), model::shell_quote(&e.path.to_string_lossy())));
            return;
        }
        match model::apps_for(&self.apps, &mime).into_iter().next() {
            Some(app) => model::launch(&app, &e.path),
            None => {
                self.status = format!("No app installed opens {} files", e.kind.label().to_lowercase());
                self.dirty = true;
            }
        }
    }

    fn selection_paths(&self) -> Vec<PathBuf> {
        self.selected.iter().filter_map(|&i| self.entries.get(i)).map(|e| e.path.clone()).collect()
    }

    fn set_clipboard(&mut self, qh: &QueueHandle<Self>, cut: bool) {
        if cut && self.block_trash_mutation() { return; }
        let paths = self.selection_paths();
        if paths.is_empty() {
            return;
        }
        self.clipboard = Some((paths.clone(), cut));
        if let Some(device) = &self.data_device {
            let source = self.data_devices.create_copy_paste_source(
                qh,
                ["x-special/gnome-copied-files", "text/uri-list", "text/plain;charset=utf-8", "text/plain"],
            );
            source.set_selection(device, self.last_serial);
            self.copy_source = Some((source, paths, cut));
        }
        self.update_status();
        self.dirty = true;
    }

    fn copy_text(&mut self, qh: &QueueHandle<Self>, text: String) {
        if let Some(device) = &self.data_device {
            let source = self.data_devices.create_copy_paste_source(
                qh, ["text/plain;charset=utf-8", "text/plain"],
            );
            source.set_selection(device, self.last_serial);
            self.copy_source = Some((source, vec![PathBuf::from(text)], false));
            self.clipboard = None;
            self.update_status();
            self.dirty = true;
        }
    }

    fn copy_paths(&mut self, qh: &QueueHandle<Self>) {
        let mut paths = self.selection_paths();
        if paths.is_empty() {
            paths.push(self.cwd.clone());
        }
        self.copy_text(qh, path_text(&paths));
    }

    fn in_trash(&self) -> bool {
        let files = model::trash_dir().join("files");
        self.cwd == files || std::fs::canonicalize(&self.cwd).ok().zip(std::fs::canonicalize(files).ok()).is_some_and(|(cwd, files)| cwd == files)
    }

    fn in_trash_tree(&self) -> bool {
        let files = model::trash_dir().join("files");
        self.cwd.starts_with(&files)
            || std::fs::canonicalize(&self.cwd).ok().zip(std::fs::canonicalize(&files).ok()).is_some_and(|(cwd, files)| cwd.starts_with(files))
    }

    fn block_trash_mutation(&mut self) -> bool {
        if self.in_trash_tree() {
            self.status = "Trash contents cannot be modified here. Select top-level items in Trash for permanent deletion, or use Empty Trash.".into();
            self.dirty = true;
            true
        } else {
            false
        }
    }

    fn confirm_delete(&mut self, paths: Vec<PathBuf>, empty: bool) {
        if paths.is_empty() {
            self.status = "Trash is empty or no items are selected".into();
            self.dirty = true;
            return;
        }
        self.edit = None;
        self.status = format!("Permanently delete {} item(s)? Cannot be restored. Ctrl+Delete confirms; Enter/Esc cancels.", paths.len());
        self.menu = Some(Menu {
            x: self.width as f32 / 2.0 - 130.0,
            y: self.height as f32 / 2.0,
            items: vec![
                ("Cancel (Enter / Esc)".into(), MenuCmd::CancelDelete),
                (if empty { "Empty Trash (Ctrl+Del)" } else { "Delete (Ctrl+Del)" }.into(), MenuCmd::ConfirmDelete(paths)),
            ],
        });
        self.dirty = true;
    }

    fn paste_edit(&mut self) {
        let Some(edit) = self.edit.as_ref() else { return; };
        let expected = edit.clone();
        if let Some((_,paths,_)) = &self.copy_source {
            self.insert_edit_text(&expected, &path_text(paths));
            return;
        }
        let Some(offer) = self.data_device.as_ref().and_then(|d| d.data().selection_offer()) else { return; };
        let mime = offer.with_mime_types(|types| ["text/plain;charset=utf-8","text/plain"].into_iter().find(|mime|types.iter().any(|t|t==mime)).map(str::to_owned));
        let Some(mime) = mime else {return;};
        let Ok(pipe) = offer.receive(mime) else {return;};
        let mut data = Vec::new();
        let _ = self.loop_handle.insert_source(pipe, move |_, file, app| {
            let mut buffer=[0u8;4096];
            match unsafe {file.get_mut()}.read(&mut buffer) {
                Ok(0) => {app.insert_edit_text(&expected,&String::from_utf8_lossy(&data));PostAction::Remove},
                Ok(n) if data.len()+n<=65536 => {data.extend_from_slice(&buffer[..n]);PostAction::Continue},
                Err(e) if matches!(e.kind(),std::io::ErrorKind::WouldBlock|std::io::ErrorKind::Interrupted) => PostAction::Continue,
                _ => PostAction::Remove,
            }
        });
    }

    fn insert_edit_text(&mut self, expected: &Edit, text: &str) {
        let Some(edit) = self.edit.as_mut().filter(|edit| *edit == expected) else {return;};
        if let Some(search) = edit.search.as_mut() {
            search.insert(text);
            self.sync_search();
            return;
        }
        if edit.select_all || (edit.field == Field::Path && self.path_selected) {edit.text.clear();edit.select_all=false;self.path_selected=false;}
        edit.text.extend(text.chars().filter(|c|!c.is_control()));
        self.dirty=true;
    }

    fn paste(&mut self) {
        if self.block_trash_mutation() { return; }
        if let Some((paths, cut)) = self.clipboard.clone() {
            self.do_paste(paths, cut);
            return;
        }
        // Files copied in another app arrive as a URI list.
        let Some(device) = &self.data_device else { return };
        let Some(offer) = device.data().selection_offer() else { return };
        let has = offer.with_mime_types(|m| m.iter().any(|x| x == "text/uri-list"));
        if !has {
            return;
        }
        let Ok(pipe) = offer.receive("text/uri-list".into()) else { return };
        let mut data = Vec::new();
        let _ = self.loop_handle.insert_source(pipe, move |_, file, app| {
            let mut buf = [0u8; 4096];
            // Safety: the pipe stays open until we return PostAction::Remove.
            let f = unsafe { file.get_mut() };
            match f.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let text = String::from_utf8_lossy(&data);
                    let paths: Vec<PathBuf> = text
                        .lines()
                        .filter_map(|l| l.trim().strip_prefix("file://"))
                        .map(|p| PathBuf::from(percent_decode(p)))
                        .collect();
                    if !paths.is_empty() {
                        app.do_paste(paths, false);
                    }
                    PostAction::Remove
                }
                Ok(n) => {
                    data.extend_from_slice(&buf[..n]);
                    PostAction::Continue
                }
            }
        });
    }

    fn do_paste(&mut self, paths: Vec<PathBuf>, cut: bool) {
        if self.block_trash_mutation() { return; }
        let dest = self.cwd.clone();
        self.status = format!("{} {} item(s)…", if cut { "Moving" } else { "Copying" }, paths.len());
        self.dirty = true;
        let (tx, rx) = channel::channel::<Result<(), String>>();
        let _ = self.loop_handle.insert_source(rx, |event, _, app| {
            if let channel::Event::Msg(result) = event {
                if let Err(e) = result {
                    app.status = format!("Couldn't paste: {e}");
                }
                app.reload();
            }
        });
        if cut {
            self.clipboard = None;
        }
        model::paste(paths, dest, cut, move |r| {
            let _ = tx.send(r);
        });
    }

    fn trash_selected(&mut self) {
        let paths = self.selection_paths();
        if self.in_trash() {
            let files = model::trash_dir().join("files");
            self.confirm_delete(paths.into_iter().filter_map(|p| p.file_name().map(|name| files.join(name))).collect(), false);
            return;
        }
        if self.block_trash_mutation() { return; }
        let mut failed = 0;
        for p in &paths {
            if model::trash(p).is_err() {
                failed += 1;
            }
        }
        self.reload();
        if failed > 0 {
            self.status = format!("{failed} item(s) couldn't be moved to the trash");
        }
    }

    fn start_rename(&mut self) {
        if self.block_trash_mutation() { return; }
        let Some(&i) = self.selected.iter().next() else { return };
        let Some(e) = self.entries.get(i) else { return };
        self.edit = Some(Edit {
            field: Field::Rename(e.path.clone()),
            text: e.name.clone(),
            select_all: false,
            search: None,
        });
        self.dirty = true;
    }

    fn commit_edit(&mut self) {
        let Some(edit) = self.edit.take() else { return };
        match &edit.field {
            Field::Path => {
                let raw = edit.text.trim();
                let path = if let Some(rest) = raw.strip_prefix('~') {
                    model::home().join(rest.trim_start_matches('/'))
                } else {
                    PathBuf::from(raw)
                };
                self.navigate(path, true);
            }
            Field::Search => {
                // Keep the filter applied; Escape clears it.
                self.edit = Some(edit);
                if let Some(&i) = self.selected.iter().next().or(Some(&0)).filter(|_| !self.entries.is_empty()) {
                    self.open_entry(i);
                }
            }
            Field::Rename(old) => {
                let name = edit.text.trim();
                if !name.is_empty() && !name.contains('/') {
                    let new = old.with_file_name(name);
                    if new != *old {
                        if new.exists() {
                            self.status = format!("\"{name}\" already exists");
                        } else if let Err(e) = std::fs::rename(&old, &new) {
                            self.status = format!("Rename failed: {e}");
                        }
                    }
                }
                self.reload();
                if let Some(i) = self.entries.iter().position(|e| e.name == name) {
                    self.selected = [i].into();
                }
            }
            Field::NewFolder(_) => {
                match model::create_folder(&self.cwd, &edit.text) {
                    Ok(path) => {
                        self.selected.clear();
                        self.anchor = None;
                        self.reload();
                        if let Some(i) = self.entries.iter().position(|e| e.path == path) {
                            self.selected = [i].into();
                            self.anchor = Some(i);
                            self.ensure_visible(i);
                        }
                    }
                    Err(err) => {
                        self.edit = Some(edit);
                        self.status = format!("Couldn't create folder: {err}");
                    }
                }
            }
        }
        self.dirty = true;
    }

    fn open_menu(&mut self, x: f32, y: f32, on_item: Option<usize>) {
        let mut items = Vec::new();
        if let Some(i) = on_item {
            if !self.selected.contains(&i) {
                self.selected = [i].into();
                self.anchor = Some(i);
            }
            let e = &self.entries[i];
            items.push(("Open".to_string(), MenuCmd::Open));
            if !e.is_dir {
                let mime = kind::mime(&e.path, e.kind);
                for app in model::apps_for(&self.apps, &mime).into_iter().take(4) {
                    if let Some(idx) = self.apps.iter().position(|a| a.id == app.id) {
                        items.push((format!("Open with {}", app.name), MenuCmd::OpenWith(idx)));
                    }
                }
            }
            if e.kind == Kind::Archive {
                items.push(("Extract here".into(), MenuCmd::ExtractHere));
            }
            items.push(("Compress to .zip".into(), MenuCmd::Compress("zip")));
            items.push(("Compress to .7z".into(), MenuCmd::Compress("7z")));
            items.push(("Compress to .tar.zst".into(), MenuCmd::Compress("tar.zst")));
            items.push(("Cut".into(), MenuCmd::Cut));
            items.push(("Copy".into(), MenuCmd::Copy));
            items.push(("Copy path".into(), MenuCmd::CopyPath));
            items.push(("Rename".into(), MenuCmd::Rename));
            items.push((if self.in_trash() { "Delete permanently…" } else { "Move to Trash" }.into(), MenuCmd::Trash));
        } else {
            self.selected.clear();
            items.push(("New folder".into(), MenuCmd::NewFolder));
            if self.clipboard.is_some() || self.data_device.as_ref().is_some_and(|d| d.data().selection_offer().is_some()) {
                items.push(("Paste".into(), MenuCmd::Paste));
            }
            items.push(("Open terminal here".into(), MenuCmd::OpenTerminal));
            items.push((
                if self.show_hidden { "Hide hidden files" } else { "Show hidden files" }.into(),
                MenuCmd::ToggleHidden,
            ));
        }
        if self.in_trash() {
            items.push(("Empty Trash…".into(), MenuCmd::EmptyTrash));
        }
        if self.in_trash_tree() {
            let root = self.in_trash();
            items.retain(|(_, cmd)| trash_menu_allowed(cmd, root));
        }
        self.menu = Some(Menu { x, y, items });
        self.update_status();
        self.dirty = true;
    }

    fn run_menu(&mut self, qh: &QueueHandle<Self>, cmd: MenuCmd) {
        self.menu = None;
        if matches!(cmd, MenuCmd::NewFolder | MenuCmd::ExtractHere | MenuCmd::Compress(_)) && self.block_trash_mutation() {
            return;
        }
        match cmd {
            MenuCmd::Open => {
                if let Some(&i) = self.selected.iter().next() {
                    self.open_entry(i);
                }
            }
            MenuCmd::OpenWith(idx) => {
                if let (Some(app), Some(&i)) = (self.apps.get(idx).cloned(), self.selected.iter().next()) {
                    model::launch(&app, &self.entries[i].path);
                }
            }
            MenuCmd::Cut => self.set_clipboard(qh, true),
            MenuCmd::Copy => self.set_clipboard(qh, false),
            MenuCmd::Paste => self.paste(),
            MenuCmd::Rename => self.start_rename(),
            MenuCmd::Trash => self.trash_selected(),
            MenuCmd::EmptyTrash => match model::trash_items(&model::trash_dir()) {
                Ok(paths) => self.confirm_delete(paths, true),
                Err(err) => self.status = format!("Couldn't read Trash: {err}"),
            },
            MenuCmd::CancelDelete => self.update_status(),
            MenuCmd::ConfirmDelete(paths) => {
                let root = model::trash_dir();
                let (tx, rx) = channel::channel::<Vec<String>>();
                let _ = self.loop_handle.insert_source(rx, |event, _, app| {
                    if let channel::Event::Msg(errors) = event {
                        app.reload();
                        if !errors.is_empty() {
                            app.status = format!("Couldn't delete {} item(s): {}", errors.len(), errors[0]);
                        }
                    }
                });
                self.status = format!("Permanently deleting {} item(s)…", paths.len());
                std::thread::spawn(move || {
                    let errors = paths.into_iter().filter_map(|path| {
                        model::delete_trash_item(&root, &path).err().map(|err| format!("{}: {err}", path.display()))
                    }).collect();
                    let _ = tx.send(errors);
                });
            }
            MenuCmd::NewFolder => {
                self.edit = Some(Edit::new_folder(&self.cwd));
                self.apply_filter();
                let i = self.entries.len() - 1;
                self.selected = [i].into();
                self.anchor = Some(i);
                self.last_click = None;
                self.ensure_visible(i);
                self.status = "Type a name for the new folder and press Enter (Esc cancels)".into();
            }
            MenuCmd::CopyPath => self.copy_paths(qh),
            MenuCmd::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.reload();
            }
            MenuCmd::ExtractHere => {
                let archives = sibling_binary("lumen-archives").unwrap_or_else(|| "lumen-archives".into());
                let files: Vec<String> = self.selection_paths().iter().map(|p| model::shell_quote(&p.to_string_lossy())).collect();
                model::spawn(&format!("{} --extract-here {}", model::shell_quote(&archives), files.join(" ")));
            }
            MenuCmd::Compress(ext) => {
                let paths = self.selection_paths();
                let base = if paths.len() == 1 {
                    paths[0].file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Archive".into())
                } else {
                    "Archive".into()
                };
                let out = model::unique_name(&self.cwd, &format!("{base}.{ext}"));
                let archives = sibling_binary("lumen-archives").unwrap_or_else(|| "lumen-archives".into());
                let files: Vec<String> = paths.iter().map(|p| model::shell_quote(&p.to_string_lossy())).collect();
                model::spawn(&format!(
                    "{} --compress {} {}",
                    model::shell_quote(&archives),
                    model::shell_quote(&out.to_string_lossy()),
                    files.join(" ")
                ));
            }
            MenuCmd::OpenTerminal => {
                let term = sibling_binary("lumen-terminal").unwrap_or_else(|| "lumen-terminal".into());
                model::spawn(&format!("cd {} && {}", model::shell_quote(&self.cwd.to_string_lossy()), model::shell_quote(&term)));
            }
        }
        self.dirty = true;
    }

    fn request_thumbs(&mut self) {
        let px = self.thumb_px();
        let range = self.view().visible_range(1.5);
        let jobs: Vec<Job> = self.entries[range]
            .iter()
            .filter(|e| e.kind.thumbnailable())
            .filter(|e| !self.thumbs.contains_key(&(e.path.clone(), e.mtime, px)))
            .map(|e| Job {
                path: e.path.clone(),
                kind: e.kind,
                mtime: e.mtime,
                size: px,
            })
            .collect();
        let keys: HashSet<(PathBuf, u64, u32)> = jobs.iter().map(|j| (j.path.clone(), j.mtime, j.size)).collect();
        if keys != self.requested {
            self.requested = keys;
            self.thumbnailer.request(jobs);
        }
        // Bound memory: drop thumbnails far outside the current folder.
        if self.thumbs.len() > 4000 {
            let cwd = self.cwd.clone();
            self.thumbs.retain(|(p, _, _), _| p.parent() == Some(cwd.as_path()));
        }
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        if !self.configured {
            return;
        }
        self.clamp_scroll();
        self.request_thumbs();
        let scale = self.scale.factor() as f32;
        let px = self.thumb_px();
        let mut canvas = Canvas::new(self.width as f32, self.height as f32, scale);
        {
            let thumbs = &self.thumbs;
            let lookup = |e: &Entry| thumbs.get(&(e.path.clone(), e.mtime, px)).cloned().flatten();
            self.view().draw(&mut canvas, &lookup);
        }
        let (pw, ph) = canvas.physical_size();
        let format = if self.use_abgr { wl_shm::Format::Abgr8888 } else { wl_shm::Format::Argb8888 };
        let Ok((buffer, out)) = self.pool.create_buffer(pw, ph, pw * 4, format) else { return };
        let src = canvas.pixmap.data();
        if self.use_abgr {
            out[..src.len()].copy_from_slice(src);
        } else {
            for (d, s) in out.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
            }
        }
        let surface = self.window.wl_surface();
        self.scale.apply(surface, self.width, self.height);
        surface.damage_buffer(0, 0, pw, ph);
        surface.frame(qh, FrameCallbackData(surface.clone()));
        let _ = buffer.attach_to(surface);
        self.window.commit();
        self.dirty = false;
        self.frame_pending = true;
    }

    fn select_click(&mut self, i: usize) {
        if self.modifiers.ctrl {
            if !self.selected.remove(&i) {
                self.selected.insert(i);
            }
            self.anchor = Some(i);
        } else if self.modifiers.shift {
            let a = self.anchor.unwrap_or(i);
            self.selected = (a.min(i)..=a.max(i)).collect();
        } else {
            self.selected = [i].into();
            self.anchor = Some(i);
        }
        self.update_status();
    }

    fn move_selection(&mut self, delta: i32) {
        if self.entries.is_empty() {
            return;
        }
        let cur = self.anchor.unwrap_or(0) as i32;
        let next = (cur + delta).clamp(0, self.entries.len() as i32 - 1) as usize;
        if self.modifiers.shift {
            let a = self.anchor.unwrap_or(next);
            self.selected = (a.min(next)..=a.max(next)).collect();
        } else {
            self.selected = [next].into();
            self.anchor = Some(next);
        }
        if !self.modifiers.shift {
            self.anchor = Some(next);
        }
        self.ensure_visible(next);
        self.update_status();
    }

    fn handle_key(&mut self, qh: &QueueHandle<Self>, event: KeyEvent) {
        let m = self.modifiers;
        // Enter defaults to Cancel; permanent deletion requires Ctrl+Delete.
        if let Some(paths) = self.menu.as_ref().and_then(|menu| menu.items.iter().find_map(|(_, cmd)| {
            if let MenuCmd::ConfirmDelete(paths) = cmd { Some(paths.clone()) } else { None }
        })) {
            if let Some(cmd) = confirmation_command(event.keysym, m.ctrl, paths) {
                self.run_menu(qh, cmd);
            }
            return;
        }
        if m.ctrl && matches!(event.keysym, Keysym::c | Keysym::C) {
            if let Some(edit) = &self.edit {
                let text = edit.search.as_ref().map_or_else(|| edit.text.clone(), |search| search.selected_text().to_string());
                self.copy_text(qh, text);
            } else if m.shift {
                self.copy_paths(qh);
            } else {
                self.set_clipboard(qh, false);
            }
            return;
        }
        if m.ctrl && matches!(event.keysym, Keysym::v | Keysym::V) && self.edit.is_some() {
            self.paste_edit();
            return;
        }
        if m.ctrl && matches!(event.keysym, Keysym::x | Keysym::X)
            && let Some(search) = self.edit.as_mut().and_then(|edit| edit.search.as_mut())
        {
            let text = search.selected_text().to_string();
            search.insert("");
            self.copy_text(qh, text);
            self.sync_search();
            return;
        }
        if !matches!(event.keysym, Keysym::Escape | Keysym::Return | Keysym::KP_Enter)
            && let Some(search) = self.edit.as_mut().and_then(|edit| edit.search.as_mut())
        {
            search.key(event.keysym, m.ctrl, m.shift);
            if !m.ctrl && !m.alt && let Some(text) = event.utf8.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) {
                search.insert(text);
            }
            self.sync_search();
            return;
        }
        if let Some(edit) = &mut self.edit {
            match event.keysym {
                Keysym::a | Keysym::A if m.ctrl => {
                    if edit.field == Field::Path { self.path_selected = true; } else { edit.select_all = true; }
                },
                Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End => {self.path_selected = false;edit.select_all = false;},
                Keysym::Delete if edit.select_all || (edit.field == Field::Path && self.path_selected) => {edit.text.clear();edit.select_all=false;self.path_selected = false;},
                Keysym::Escape => {
                    let refresh = matches!(edit.field, Field::Search | Field::NewFolder(_));
                    if matches!(edit.field, Field::NewFolder(_)) {
                        self.selected.clear();
                        self.anchor = None;
                    }
                    self.edit = None;
                    if refresh {
                        self.apply_filter();
                        self.update_status();
                    }
                }
                Keysym::Return | Keysym::KP_Enter => self.commit_edit(),
                Keysym::BackSpace => {
                    if m.ctrl || edit.select_all || (edit.field == Field::Path && self.path_selected) {
                        edit.select_all = false;
                        self.path_selected = false;
                        edit.text.clear();
                    } else {
                        edit.text.pop();
                    }
                }
                _ => {
                    if let Some(t) = event.utf8.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
                        && !m.ctrl
                    {
                        if edit.select_all || (edit.field == Field::Path && self.path_selected) {edit.text.clear();edit.select_all=false;self.path_selected = false;}
                        edit.text.push_str(t);
                    }
                }
            }
            self.dirty = true;
            return;
        }
        let per_row = if self.mode == ViewMode::Grid { self.view().columns() as i32 } else { 1 };
        match event.keysym {
            Keysym::Left if m.alt => self.go_back(),
            Keysym::Right if m.alt => self.go_forward(),
            Keysym::Up if m.alt => self.go_up(),
            Keysym::BackSpace => self.go_back(),
            Keysym::Left if self.mode == ViewMode::Grid => self.move_selection(-1),
            Keysym::Right if self.mode == ViewMode::Grid => self.move_selection(1),
            Keysym::Up => self.move_selection(-per_row),
            Keysym::Down => self.move_selection(per_row),
            Keysym::Home => self.move_selection(-(self.entries.len() as i32)),
            Keysym::End => self.move_selection(self.entries.len() as i32),
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(&i) = self.selected.iter().next() {
                    self.open_entry(i);
                }
            }
            Keysym::Delete => self.trash_selected(),
            Keysym::F2 => self.start_rename(),
            Keysym::F5 => self.reload(),
            Keysym::Escape => {
                self.menu = None;
                self.selected.clear();
                self.update_status();
            }
            Keysym::a if m.ctrl => {
                self.selected = (0..self.entries.len()).collect();
                self.update_status();
            }
            Keysym::x if m.ctrl => self.set_clipboard(qh, true),
            Keysym::v if m.ctrl => self.paste(),
            Keysym::h if m.ctrl => {
                self.show_hidden = !self.show_hidden;
                self.reload();
            }
            Keysym::l if m.ctrl => {
                self.path_selected = true;
                self.edit = Some(Edit {
                    field: Field::Path,
                    text: self.cwd.to_string_lossy().into_owned(),
                    select_all: false,
                    search: None,
                });
            }
            Keysym::f if m.ctrl => {
                self.edit = Some(Edit::search(String::new()));
            }
            Keysym::N if m.ctrl && m.shift => self.run_menu(qh, MenuCmd::NewFolder),
            Keysym::plus | Keysym::equal if m.ctrl => self.zoom(16.0),
            Keysym::minus if m.ctrl => self.zoom(-16.0),
            _ => {
                // Typing starts a search, like the Windows search box.
                if let Some(t) = event.utf8.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
                    && !m.ctrl
                    && !m.alt
                {
                    self.edit = Some(Edit::search(t.to_string()));
                    self.apply_filter();
                    self.selected.clear();
                    if !self.entries.is_empty() {
                        self.selected.insert(0);
                        self.anchor = Some(0);
                    }
                    self.update_status();
                }
            }
        }
        self.dirty = true;
    }

    fn zoom(&mut self, delta: f32) {
        self.tile = preferences::clamp_zoom(self.tile + delta);
        if let Err(err) = preferences::save_zoom(&preferences::zoom_path(), self.tile) {
            eprintln!("Could not save Files zoom: {err}");
        }
        self.mode = ViewMode::Grid;
        self.dirty = true;
    }

    fn click(&mut self, qh: &QueueHandle<Self>, button: u32, x: f32, y: f32) {
        let hit = self.view().hit(x, y);
        if button != BTN_LEFT && self.menu.as_ref().is_some_and(|m| m.items.iter().any(|(_, cmd)| matches!(cmd, MenuCmd::ConfirmDelete(_)))) {
            self.run_menu(qh, MenuCmd::CancelDelete);
            return;
        }
        if let Some(Hit::Menu(i)) = &hit {
            if let Some(cmd) = self.menu.as_ref().and_then(|m| m.items.get(*i)).map(|(_, c)| c.clone()) {
                self.run_menu(qh, cmd);
            }
            return;
        }
        if self.menu.take().is_some() && button != BTN_RIGHT {
            self.dirty = true;
            return;
        }
        // New folders are created only by Enter; clicking away cancels the draft.
        if let Some(Field::NewFolder(path)) = self.edit.as_ref().map(|e| &e.field) {
            if button == BTN_LEFT && matches!(hit, Some(Hit::Item(i)) if self.entries[i].path == *path) {
                return;
            }
            self.edit = None;
            self.apply_filter();
            self.selected.clear();
            self.anchor = None;
            self.update_status();
            self.dirty = true;
            // The draft disappeared, so item indices must be hit-tested again.
            return self.click(qh, button, x, y);
        }
        // Clicking elsewhere commits a rename.
        if matches!(self.edit.as_ref().map(|e| &e.field), Some(Field::Rename(_))) {
            self.commit_edit();
        } else if matches!(self.edit.as_ref().map(|e| &e.field), Some(Field::Path)) && hit != Some(Hit::PathBar) {
            self.edit = None;
        }
        if button == BTN_MIDDLE {
            if let Some(Hit::Item(i)) = hit
                && self.entries[i].is_dir
            {
                let p = self.entries[i].path.clone();
                model::spawn(&format!("{} {}", model::shell_quote(&std::env::current_exe().unwrap_or_default().to_string_lossy()), model::shell_quote(&p.to_string_lossy())));
            }
            return;
        }
        match hit {
            Some(Hit::Back) => self.go_back(),
            Some(Hit::Forward) => self.go_forward(),
            Some(Hit::Up) => self.go_up(),
            Some(Hit::Refresh) => self.reload(),
            Some(Hit::Crumb(_)) => {},
            Some(Hit::Copy) => self.set_clipboard(qh, false),
            Some(Hit::Paste) => self.paste(),
            Some(Hit::PathBar) => {
                self.path_selected = true;
                self.edit = Some(Edit {
                    field: Field::Path,
                    text: self.cwd.to_string_lossy().into_owned(),
                    select_all: false,
                    search: None,
                });
            }
            Some(Hit::Search) => {
                if !matches!(self.edit.as_ref().map(|e| &e.field), Some(Field::Search)) {
                    self.edit = Some(Edit::search(String::new()));
                }
            }
            Some(Hit::ViewToggle) => {
                self.mode = if self.mode == ViewMode::Grid { ViewMode::List } else { ViewMode::Grid };
                self.requested.clear();
            }
            Some(Hit::Side(i)) => {
                let path = self.side[i].path.clone();
                self.navigate(path, true);
            }
            Some(Hit::Header(sort)) => {
                self.sort = sort;
                self.reload();
            }
            Some(Hit::Item(i)) => {
                if button == BTN_RIGHT {
                    self.open_menu(x, y, Some(i));
                    return;
                }
                let now = Instant::now();
                let double = self
                    .last_click
                    .is_some_and(|(j, t)| j == i && now.duration_since(t) < Duration::from_millis(450));
                self.last_click = Some((i, now));
                if double && !self.modifiers.ctrl && !self.modifiers.shift {
                    self.last_click = None;
                    self.open_entry(i);
                } else {
                    self.select_click(i);
                }
            }
            Some(Hit::Empty) => {
                if button == BTN_RIGHT {
                    self.open_menu(x, y, None);
                    return;
                }
                if !self.modifiers.ctrl {
                    self.selected.clear();
                    self.update_status();
                }
            }
            _ => {}
        }
        self.dirty = true;
    }
}

fn sibling_binary(name: &str) -> Option<String> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let p = dir.join(name);
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(path: &Path) -> String {
    let mut out = String::new();
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn sidebar() -> Vec<SideItem> {
    let mut side = vec![SideItem {
        label: "Home".into(),
        path: model::home(),
        symbol: Symbol::Folder,
        section: Some("Quick access"),
    }];
    for (name, path) in model::user_dirs() {
        let symbol = match name.as_str() {
            "Desktop" => Symbol::Monitor,
            "Documents" => Symbol::Document,
            "Downloads" => Symbol::ArrowDown,
            "Pictures" => Symbol::Image,
            "Music" => Symbol::Music,
            "Videos" => Symbol::Play,
            _ => Symbol::Folder,
        };
        side.push(SideItem {
            label: name,
            path,
            symbol,
            section: None,
        });
    }
    side.push(SideItem {
        label: "File System".into(),
        path: PathBuf::from("/"),
        symbol: Symbol::Monitor,
        section: Some("Devices"),
    });
    for (name, path) in model::drives() {
        side.push(SideItem {
            label: name,
            path,
            symbol: Symbol::Folder,
            section: None,
        });
    }
    side.push(SideItem {
        label: "Trash".into(),
        path: model::trash_dir().join("files"),
        symbol: Symbol::Close,
        section: Some("Other"),
    });
    side
}

fn main() {
    let start = std::env::args()
        .nth(1)
        .map(|a| PathBuf::from(a.strip_prefix("file://").map(percent_decode).unwrap_or(a)))
        .filter(|p| p.is_dir())
        .unwrap_or_else(model::home);

    let conn = Connection::connect_to_env().expect("lumen-files needs a Wayland session");
    let (globals, queue) = registry_queue_init::<App>(&conn).expect("registry");
    let qh = queue.handle();
    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("event loop");
    WaylandSource::new(conn.clone(), queue).insert(event_loop.handle()).expect("wayland source");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let xdg = XdgShell::bind(&globals, &qh).expect("xdg_shell");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let data_devices = DataDeviceManagerState::bind(&globals, &qh).expect("data device manager");

    let surface = compositor.create_surface(&qh);
    let window = xdg.create_window(surface, WindowDecorations::RequestServer, &qh);
    window.set_title("Files");
    window.set_app_id(APP_ID);
    window.set_min_size(Some((560, 360)));
    let scale = lumen_app::SurfaceScale::bind(&globals, window.wl_surface(), &qh);
    window.commit();

    let (tx, rx) = channel::channel::<ThumbResult>();
    event_loop
        .handle()
        .insert_source(rx, |event, _, app: &mut App| {
            if let channel::Event::Msg(r) = event {
                let key = (r.job.path, r.job.mtime, r.job.size);
                app.requested.remove(&key);
                app.thumbs.insert(key, r.image);
                app.dirty = true;
            }
        })
        .expect("thumb channel");

    // Pick up changes made by other programs.
    event_loop
        .handle()
        .insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, app| {
            let now = std::fs::metadata(&app.cwd).and_then(|m| m.modified()).ok();
            if now != app.dir_mtime && app.menu.is_none() && app.edit.as_ref().is_none_or(|e| e.field == Field::Search) {
                app.reload();
            }
            TimeoutAction::ToDuration(Duration::from_secs(1))
        })
        .expect("refresh timer");

    let mut app = App {
        registry: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        pool: SlotPool::new(1024 * 1024 * 32, &shm).expect("shm pool"),
        use_abgr: false,
        shm,
        data_devices,
        data_device: None,
        copy_source: None,
        window,
        loop_handle: event_loop.handle(),
        palette: AppPalette::load(),
        fonts: Fonts::load(None),
        apps: model::load_apps(),
        side: sidebar(),
        cwd: start.clone(),
        all: Vec::new(),
        entries: Vec::new(),
        back: Vec::new(),
        forward: Vec::new(),
        selected: BTreeSet::new(),
        anchor: None,
        mode: ViewMode::Grid,
        tile: preferences::load_zoom(&preferences::zoom_path()),
        scroll: 0.0,
        sort: SortBy::Name,
        show_hidden: false,
        edit: None,
        path_selected: false,
        menu: None,
        hover: None,
        status: String::new(),
        clipboard: None,
        dir_mtime: None,
        thumbnailer: Thumbnailer::new(tx),
        thumbs: HashMap::new(),
        requested: HashSet::new(),
        width: 1100,
        height: 700,
        scale,
        configured: false,
        dirty: true,
        frame_pending: false,
        exit: false,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        last_serial: 0,
        pointer_pos: (0.0, 0.0),
        last_click: None,
    };
    app.use_abgr = app.shm.formats().contains(&wl_shm::Format::Abgr8888);
    app.navigate(start, false);

    let mut watcher = lumen_ui::palette::PaletteWatcher::default();
    while !app.exit {
        if event_loop.dispatch(Duration::from_millis(16), &mut app).is_err() {
            break;
        }
        if let Some(err) = conn.protocol_error() {
            eprintln!("Wayland protocol error: {err}");
            break;
        }
        if let Some(p) = watcher.poll() {
            app.palette = p;
            app.dirty = true;
        }
        if app.dirty && !app.frame_pending {
            app.draw(&qh);
        }
    }
}

impl lumen_app::FractionalScaleHandler for App {
    fn preferred_scale(&mut self, _: &QueueHandle<Self>, factor: f64) {
        if self.scale.set_preferred(factor) {
            self.requested.clear();
            self.dirty = true;
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, factor: i32) {
        if self.scale.set_integer(factor) {
            self.requested.clear();
            self.dirty = true;
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.frame_pending = false;
        // Draw once after dispatch, after all queued resize configurations and
        // buffer releases have been processed.
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.exit = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, configure: WindowConfigure, _: u32) {
        self.width = configure.new_size.0.map(|v| v.get()).unwrap_or(self.width);
        self.height = configure.new_size.1.map(|v| v.get()).unwrap_or(self.height);
        self.configured = true;
        self.dirty = true;
        // A configure is not a frame callback. Rendering every configure here
        // can allocate gigabytes before the queued wl_buffer.release events
        // run, eventually overflowing wl_shm_pool's signed 32-bit size.
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.data_device.is_none() {
            self.data_device = Some(self.data_devices.get_data_device(qh, &seat));
        }
    }
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let qh2 = qh.clone();
            self.keyboard = self
                .seat_state
                .get_keyboard_with_repeat(
                    qh,
                    &seat,
                    None,
                    self.loop_handle.clone(),
                    Box::new(move |app, _kb, event| app.handle_key(&qh2, event)),
                )
                .ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
        if self.data_device.is_none() {
            self.data_device = Some(self.data_devices.get_data_device(qh, &seat));
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard
            && let Some(k) = self.keyboard.take()
        {
            k.release();
        }
        if capability == Capability::Pointer
            && let Some(p) = self.pointer.take()
        {
            p.release();
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, serial: u32, _: &[u32], _: &[Keysym]) {
        self.last_serial = serial;
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, serial: u32, event: KeyEvent) {
        self.last_serial = serial;
        self.handle_key(qh, event);
    }
    fn repeat_key(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        if self.menu.as_ref().is_some_and(|menu| menu.items.iter().any(|(_, cmd)| matches!(cmd, MenuCmd::ConfirmDelete(_)))) {
            return;
        }
        self.handle_key(qh, event);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, modifiers: Modifiers, _: RawModifiers, _: u32) {
        self.modifiers = modifiers;
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            if &event.surface != self.window.wl_surface() {
                continue;
            }
            self.pointer_pos = event.position;
            let (x, y) = (event.position.0 as f32, event.position.1 as f32);
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    let hover = self.view().hit(x, y);
                    if hover != self.hover {
                        self.hover = hover;
                        self.dirty = true;
                    }
                }
                PointerEventKind::Leave { .. } => {
                    self.hover = None;
                    self.dirty = true;
                }
                PointerEventKind::Press { button, serial, .. } => {
                    self.last_serial = serial;
                    // Mouse back/forward buttons.
                    match button {
                        0x113 => self.go_back(),
                        0x114 => self.go_forward(),
                        BTN_LEFT | BTN_RIGHT | BTN_MIDDLE => self.click(qh, button, x, y),
                        _ => {}
                    }
                    self.dirty = true;
                }
                PointerEventKind::Axis { vertical, .. } => {
                    let delta = if vertical.discrete != 0 {
                        vertical.discrete as f32 * 48.0
                    } else {
                        vertical.absolute as f32
                    };
                    if self.modifiers.ctrl {
                        self.zoom(if delta < 0.0 { 16.0 } else { -16.0 });
                    } else {
                        self.scroll += delta;
                        self.clamp_scroll();
                        let hover = self.view().hit(x, y);
                        self.hover = hover;
                    }
                    self.dirty = true;
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl DataDeviceHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64, _: &wl_surface::WlSurface) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {self.dirty=true;}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}

impl DataOfferHandler for App {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl DataSourceHandler for App {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, mime: String, pipe: WritePipe) {
        let Some((s, paths, cut)) = &self.copy_source else { return };
        if s.inner() != source {
            return;
        }
        let uris: Vec<String> = paths.iter().map(|p| format!("file://{}", percent_encode(p))).collect();
        let body = match mime.as_str() {
            "x-special/gnome-copied-files" => format!("{}\n{}", if *cut { "cut" } else { "copy" }, uris.join("\n")),
            "text/uri-list" => uris.join("\r\n") + "\r\n",
            _ => paths.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n"),
        };
        let mut f = File::from(OwnedFd::from(pipe));
        let _ = f.write_all(body.as_bytes());
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.copy_source.as_ref().is_some_and(|(s, _, _)| s.inner() == source) {
            self.copy_source = None;
            self.clipboard = None;
            self.update_status();
            self.dirty = true;
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(App);

// Keep menu availability aligned with keyboard/action guards. Only top-level
// trash payloads can be deleted together with their .trashinfo metadata.
fn trash_menu_allowed(cmd: &MenuCmd, root: bool) -> bool {
    match cmd {
        MenuCmd::Cut | MenuCmd::Paste | MenuCmd::Rename | MenuCmd::NewFolder
        | MenuCmd::ExtractHere | MenuCmd::Compress(_) => false,
        MenuCmd::Trash | MenuCmd::EmptyTrash => root,
        _ => true,
    }
}

fn confirmation_command(key: Keysym, ctrl: bool, paths: Vec<PathBuf>) -> Option<MenuCmd> {
    match key {
        Keysym::Escape | Keysym::Return | Keysym::KP_Enter => Some(MenuCmd::CancelDelete),
        Keysym::Delete if ctrl => Some(MenuCmd::ConfirmDelete(paths)),
        _ => None,
    }
}

fn path_text(paths: &[PathBuf]) -> String {
    paths.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod clipboard_tests {
    use super::*;

    #[test]
    fn trash_menus_exclude_metadata_breaking_mutations_at_root_and_below() {
        for root in [true, false] {
            for cmd in [MenuCmd::Cut, MenuCmd::Paste, MenuCmd::Rename, MenuCmd::NewFolder,
                MenuCmd::ExtractHere, MenuCmd::Compress("zip")] {
                assert!(!trash_menu_allowed(&cmd, root));
            }
            for cmd in [MenuCmd::Open, MenuCmd::Copy, MenuCmd::CopyPath] {
                assert!(trash_menu_allowed(&cmd, root));
            }
            assert_eq!(trash_menu_allowed(&MenuCmd::Trash, root), root);
            assert_eq!(trash_menu_allowed(&MenuCmd::EmptyTrash, root), root);
        }
    }

    #[test]
    fn confirmation_defaults_to_cancel_and_requires_explicit_confirm() {
        let paths = vec![PathBuf::from("/disposable/Trash/files/selected")];
        for key in [Keysym::Escape, Keysym::Return, Keysym::KP_Enter] {
            assert_eq!(confirmation_command(key, false, paths.clone()), Some(MenuCmd::CancelDelete));
        }
        assert_eq!(confirmation_command(Keysym::Delete, false, paths.clone()), None);
        assert_eq!(confirmation_command(Keysym::space, false, paths.clone()), None);
        assert_eq!(confirmation_command(Keysym::Delete, true, paths.clone()), Some(MenuCmd::ConfirmDelete(paths)));
    }

    #[test]
    fn paths_are_plain_text_in_selection_order() {
        assert_eq!(path_text(&["/tmp/a b".into(), "/tmp/é#c".into()]), "/tmp/a b\n/tmp/é#c");
    }
}
