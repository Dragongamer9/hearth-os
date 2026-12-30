//! Lumen Terminal: a small Wayland terminal emulator.
//!
//! Terminal state and the PTY come from `alacritty_terminal`; drawing is done on
//! the CPU into a shared-memory buffer with an embedded font, using the colours
//! Lumen generated for the desktop.

mod colors;
mod input;
mod render;

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    os::fd::OwnedFd,
    sync::Arc,
    time::Duration,
};

use alacritty_terminal::{
    event::{Event as TermEvent, EventListener, WindowSize},
    event_loop::{EventLoop as PtyLoop, EventLoopSender, Msg},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{Config as TermConfig, Term, TermMode},
    tty,
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    data_device_manager::{
        DataDeviceManagerState, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
    },
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{EventLoop, LoopHandle, PostAction, channel},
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
        pointer::{BTN_LEFT, BTN_MIDDLE, PointerEvent, PointerEventKind, PointerHandler},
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

use crate::{colors::Palette, render::Renderer};

const APP_ID: &str = "lumen-terminal";
const FONT_SIZE: f32 = 14.0;
const PADDING: u32 = 8;

/// Forwards terminal events from the PTY thread into the main loop.
#[derive(Clone)]
struct Proxy(channel::Sender<TermEvent>);

impl EventListener for Proxy {
    fn send_event(&self, event: TermEvent) {
        let _ = self.0.send(event);
    }
}

/// Terminal dimensions in cells.
#[derive(Clone, Copy)]
struct GridSize {
    cols: usize,
    lines: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

struct App {
    registry: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    shm: Shm,
    data_devices: DataDeviceManagerState,
    data_device: Option<DataDevice>,
    copy_source: Option<(CopyPasteSource, String)>,
    pool: SlotPool,
    window: Window,
    loop_handle: LoopHandle<'static, App>,

    term: Arc<FairMutex<Term<Proxy>>>,
    pty: EventLoopSender,
    renderer: Renderer,
    palette: Palette,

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
    selecting: bool,
    pending_copy: bool,
    pointer_pos: (f64, f64),
    focused: bool,
}

impl App {
    fn grid_size(&self) -> GridSize {
        let (cw, ch) = self.renderer.cell_size_logical();
        let cols = ((self.width.saturating_sub(PADDING * 2)) as f32 / cw).floor().max(2.0) as usize;
        let lines = ((self.height.saturating_sub(PADDING * 2)) as f32 / ch).floor().max(1.0) as usize;
        GridSize { cols, lines }
    }

    fn resize_terminal(&mut self) {
        let size = self.grid_size();
        let (cw, ch) = self.renderer.cell_size_logical();
        self.term.lock().resize(size);
        let _ = self.pty.send(Msg::Resize(WindowSize {
            num_lines: size.lines as u16,
            num_cols: size.cols as u16,
            cell_width: cw as u16,
            cell_height: ch as u16,
        }));
    }

    fn write_pty(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            let _ = self.pty.send(Msg::Input(bytes.into()));
        }
    }

    fn request_redraw(&mut self, qh: &QueueHandle<Self>) {
        self.dirty = true;
        if !self.frame_pending && self.configured {
            self.draw(qh);
        }
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        if !self.configured {
            return;
        }
        let scale = self.scale.factor() as f32;
        let (pw, ph) = self.scale.pixels(self.width, self.height);
        let stride = pw * 4;
        let Ok((buffer, canvas)) = self.pool.create_buffer(pw, ph, stride, wl_shm::Format::Argb8888) else {
            return;
        };
        {
            let term = self.term.lock();
            self.renderer
                .draw(canvas, pw as u32, ph as u32, scale, &term, &self.palette, self.focused);
        }
        let surface = self.window.wl_surface();
        self.scale.apply(surface, self.width, self.height);
        surface.damage_buffer(0, 0, pw, ph);
        surface.frame(qh, smithay_client_toolkit::compositor::FrameCallbackData(surface.clone()));
        let _ = buffer.attach_to(surface);
        self.window.commit();
        self.dirty = false;
        self.frame_pending = true;
    }

    /// Converts a surface position to a grid point.
    fn point_at(&self, x: f64, y: f64) -> (Point, Side) {
        let (cw, ch) = self.renderer.cell_size_logical();
        let term = self.term.lock();
        let col = ((x - PADDING as f64) / cw as f64).max(0.0);
        let row = ((y - PADDING as f64) / ch as f64).max(0.0) as usize;
        let row = row.min(term.screen_lines().saturating_sub(1));
        let column = (col as usize).min(term.columns() - 1);
        let side = if col.fract() < 0.5 { Side::Left } else { Side::Right };
        let offset = term.grid().display_offset() as i32;
        (Point::new(Line(row as i32 - offset), Column(column)), side)
    }

    fn copy(&mut self, qh: &QueueHandle<Self>) {
        let text = self.term.lock().selection_to_string();
        let (Some(text), Some(device)) = (text, &self.data_device) else {
            return;
        };
        let source = self
            .data_devices
            .create_copy_paste_source(qh, ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"]);
        source.set_selection(device, self.last_serial);
        self.copy_source = Some((source, text));
    }

    fn paste(&mut self) {
        let Some(device) = &self.data_device else { return };
        let Some(offer) = device.data().selection_offer() else { return };
        let mime = offer.with_mime_types(|m| {
            ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]
                .iter()
                .find(|want| m.iter().any(|x| x == *want))
                .map(|s| s.to_string())
        });
        let Some(mime) = mime else { return };
        let Ok(pipe) = offer.receive(mime) else { return };
        let mut data = Vec::new();
        let _ = self.loop_handle.insert_source(pipe, move |_, file, app| {
            let mut buf = [0u8; 4096];
            // Safety: the pipe stays open until we return PostAction::Remove.
            let f = unsafe { file.get_mut() };
            match f.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let text = String::from_utf8_lossy(&data).replace("\r\n", "\r").replace('\n', "\r");
                    let bracketed = app.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
                    let mut bytes = Vec::new();
                    if bracketed {
                        bytes.extend_from_slice(b"\x1b[200~");
                    }
                    bytes.extend_from_slice(text.as_bytes());
                    if bracketed {
                        bytes.extend_from_slice(b"\x1b[201~");
                    }
                    app.write_pty(bytes);
                    PostAction::Remove
                }
                Ok(n) => {
                    data.extend_from_slice(&buf[..n]);
                    PostAction::Continue
                }
            }
        });
    }
}

fn main() {
    let conn = Connection::connect_to_env().expect("lumen-terminal needs a Wayland session");
    let (globals, queue) = registry_queue_init::<App>(&conn).expect("registry");
    let qh = queue.handle();
    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("event loop");
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .expect("wayland source");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let xdg = XdgShell::bind(&globals, &qh).expect("xdg_shell");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let data_devices = DataDeviceManagerState::bind(&globals, &qh).expect("data device manager");

    let surface = compositor.create_surface(&qh);
    let window = xdg.create_window(surface, WindowDecorations::RequestServer, &qh);
    window.set_title("Terminal");
    window.set_app_id(APP_ID);
    window.set_min_size(Some((240, 120)));
    let scale = lumen_app::SurfaceScale::bind(&globals, window.wl_surface(), &qh);
    window.commit();

    let renderer = Renderer::new(FONT_SIZE);
    let palette = Palette::load();

    // Terminal + PTY.
    let (tx, rx) = channel::channel::<TermEvent>();
    let proxy = Proxy(tx);
    let size = GridSize { cols: 100, lines: 30 };
    let term = Arc::new(FairMutex::new(Term::new(TermConfig::default(), &size, proxy.clone())));
    let mut env = HashMap::new();
    env.insert("TERM".to_string(), "xterm-256color".to_string());
    env.insert("COLORTERM".to_string(), "truecolor".to_string());
    env.insert("TERM_PROGRAM".to_string(), "lumen-terminal".to_string());
    let options = tty::Options {
        shell: None,
        working_directory: std::env::var_os("HOME").map(Into::into),
        drain_on_exit: false,
        env,
    };
    let (cw, ch) = renderer.cell_size_logical();
    let pty = tty::new(
        &options,
        WindowSize {
            num_lines: size.lines as u16,
            num_cols: size.cols as u16,
            cell_width: cw as u16,
            cell_height: ch as u16,
        },
        0,
    )
    .expect("failed to spawn shell");
    let pty_loop = PtyLoop::new(term.clone(), proxy, pty, false, false).expect("pty loop");
    let pty_tx = pty_loop.channel();
    pty_loop.spawn();

    event_loop
        .handle()
        .insert_source(rx, move |event, _, app: &mut App| {
            let channel::Event::Msg(event) = event else { return };
            match event {
                TermEvent::Wakeup | TermEvent::CursorBlinkingChange | TermEvent::MouseCursorDirty => app.dirty = true,
                TermEvent::Title(t) => app.window.set_title(t),
                TermEvent::ResetTitle => app.window.set_title("Terminal"),
                TermEvent::PtyWrite(text) => app.write_pty(text.into_bytes()),
                TermEvent::ClipboardStore(_, text) => app.copy_source_text(text),
                TermEvent::Exit | TermEvent::ChildExit(_) => app.exit = true,
                _ => {}
            }
        })
        .expect("term events");

    let mut app = App {
        registry: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        pool: SlotPool::new(1024 * 1024 * 16, &shm).expect("shm pool"),
        shm,
        data_devices,
        data_device: None,
        copy_source: None,
        window,
        loop_handle: event_loop.handle(),
        term,
        pty: pty_tx,
        renderer,
        palette,
        width: 960,
        height: 600,
        scale,
        configured: false,
        dirty: true,
        frame_pending: false,
        exit: false,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        last_serial: 0,
        selecting: false,
        pending_copy: false,
        pointer_pos: (0.0, 0.0),
        focused: true,
    };

    let mut watcher = lumen_ui::palette::PaletteWatcher::default();
    while !app.exit {
        if event_loop.dispatch(Duration::from_millis(16), &mut app).is_err() {
            break;
        }
        if let Some(err) = conn.protocol_error() {
            eprintln!("Wayland protocol error: {err}");
            break;
        }
        if watcher.poll().is_some() {
            app.palette = Palette::load();
            app.dirty = true;
        }
        if app.dirty && !app.frame_pending {
            app.draw(&qh);
        }
    }
    let _ = app.pty.send(Msg::Shutdown);
}

impl App {
    fn copy_source_text(&mut self, text: String) {
        if let Some((_, t)) = &mut self.copy_source {
            *t = text;
        }
    }
}

impl lumen_app::FractionalScaleHandler for App {
    fn preferred_scale(&mut self, qh: &QueueHandle<Self>, factor: f64) {
        if self.scale.set_preferred(factor) {
            self.renderer.set_scale(factor as f32);
            self.request_redraw(qh);
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_surface::WlSurface, factor: i32) {
        if self.scale.set_integer(factor) {
            self.renderer.set_scale(self.scale.factor() as f32);
            self.request_redraw(qh);
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.frame_pending = false;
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
        let (cw, ch) = self.renderer.cell_size_logical();
        self.width = configure
            .new_size
            .0
            .map(|v| v.get())
            .unwrap_or((cw * 100.0) as u32 + PADDING * 2);
        self.height = configure
            .new_size
            .1
            .map(|v| v.get())
            .unwrap_or((ch * 30.0) as u32 + PADDING * 2);
        self.focused = configure.is_activated();
        self.configured = true;
        self.resize_terminal();
        self.dirty = true;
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
            let kb = self.seat_state.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                self.loop_handle.clone(),
                Box::new(|app, _kb, event| app.handle_key(event, true)),
            );
            self.keyboard = kb.ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
        if self.data_device.is_none() {
            self.data_device = Some(self.data_devices.get_data_device(qh, &seat));
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl App {
    fn handle_key(&mut self, event: KeyEvent, _repeat: bool) {
        let mods = self.modifiers;
        // Clipboard shortcuts.
        if mods.ctrl && mods.shift {
            match event.keysym {
                Keysym::C | Keysym::c => {
                    self.pending_copy = true;
                    return;
                }
                Keysym::V | Keysym::v => {
                    self.paste();
                    return;
                }
                _ => {}
            }
        }
        if mods.shift {
            let page = self.term.lock().screen_lines() as i32;
            match event.keysym {
                Keysym::Page_Up => {
                    self.term.lock().scroll_display(Scroll::Delta(page));
                    self.dirty = true;
                    return;
                }
                Keysym::Page_Down => {
                    self.term.lock().scroll_display(Scroll::Delta(-page));
                    self.dirty = true;
                    return;
                }
                _ => {}
            }
        }
        let mode = *self.term.lock().mode();
        if let Some(bytes) = input::key_bytes(&event, &mods, mode) {
            // Typing jumps back to the bottom and clears the selection.
            {
                let mut term = self.term.lock();
                term.scroll_display(Scroll::Bottom);
                term.selection = None;
            }
            self.write_pty(bytes);
        }
    }
}

impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, serial: u32, _: &[u32], _: &[Keysym]) {
        self.last_serial = serial;
        self.focused = true;
        self.dirty = true;
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {
        self.focused = false;
        self.dirty = true;
    }
    fn press_key(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, serial: u32, event: KeyEvent) {
        self.last_serial = serial;
        self.handle_key(event, false);
        if std::mem::take(&mut self.pending_copy) {
            self.copy(qh);
        }
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.handle_key(event, true);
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
            match event.kind {
                PointerEventKind::Press { button, serial, .. } => {
                    self.last_serial = serial;
                    if button == BTN_LEFT {
                        let (point, side) = self.point_at(event.position.0, event.position.1);
                        self.term.lock().selection = Some(Selection::new(SelectionType::Simple, point, side));
                        self.selecting = true;
                        self.dirty = true;
                    } else if button == BTN_MIDDLE {
                        self.paste();
                    }
                }
                PointerEventKind::Release { button, .. } => {
                    if button == BTN_LEFT && self.selecting {
                        self.selecting = false;
                        let empty = self.term.lock().selection.as_ref().is_none_or(|s| s.is_empty());
                        if empty {
                            self.term.lock().selection = None;
                        } else {
                            // Selecting copies, like most Linux terminals.
                            self.copy(qh);
                        }
                        self.dirty = true;
                    }
                }
                PointerEventKind::Motion { .. } => {
                    if self.selecting {
                        let (point, side) = self.point_at(event.position.0, event.position.1);
                        if let Some(sel) = self.term.lock().selection.as_mut() {
                            sel.update(point, side);
                        }
                        self.dirty = true;
                    }
                }
                PointerEventKind::Axis { vertical, .. } => {
                    let lines = if vertical.discrete != 0 {
                        -vertical.discrete * 3
                    } else {
                        (-vertical.absolute / 12.0).round() as i32
                    };
                    if lines == 0 {
                        continue;
                    }
                    let mode = *self.term.lock().mode();
                    if mode.contains(TermMode::ALT_SCREEN) {
                        let key: &[u8] = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
                        let bytes: Vec<u8> = key.iter().copied().cycle().take(key.len() * lines.unsigned_abs() as usize).collect();
                        self.write_pty(bytes);
                    } else {
                        self.term.lock().scroll_display(Scroll::Delta(lines));
                        self.dirty = true;
                    }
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
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}

impl DataOfferHandler for App {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl DataSourceHandler for App {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, _mime: String, pipe: WritePipe) {
        if let Some((s, text)) = &self.copy_source
            && s.inner() == source
        {
            let mut f = File::from(OwnedFd::from(pipe));
            let _ = f.write_all(text.as_bytes());
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.copy_source.as_ref().is_some_and(|(s, _)| s.inner() == source) {
            self.copy_source = None;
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
