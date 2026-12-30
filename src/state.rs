use std::{
    cell::{Cell, RefCell},
    ffi::OsString,
    sync::Arc,
    time::{Duration, Instant},
};

use smithay::{
    delegate_dispatch2,
    desktop::{PopupManager, Space, Window, WindowSurfaceType, layer_map_for_output},
    input::{
        Seat, SeatState,
        keyboard::{KeyboardHandle, XkbConfig},
        pointer::{CursorImageStatus, PointerHandle},
    },
    output::Output,
    reexports::{
        calloop::{Interest, LoopHandle, LoopSignal, Mode, PostAction, generic::Generic},
        wayland_server::{
            Display, DisplayHandle, Resource,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
    },
    utils::{Clock, Logical, Monotonic, Point, Rectangle, Size},
    wayland::{
        commit_timing::CommitTimingManagerState,
        compositor::{CompositorClientState, CompositorState},
        content_type::ContentTypeState,
        cursor_shape::CursorShapeManagerState,
        dmabuf::{DmabufGlobal, DmabufState},
        drm_syncobj::DrmSyncobjState,
        fifo::FifoManagerState,
        fractional_scale::FractionalScaleManagerState,
        idle_inhibit::IdleInhibitManagerState,
        keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitState,
        output::OutputManagerState,
        pointer_constraints::PointerConstraintsState,
        pointer_gestures::PointerGesturesState,
        presentation::PresentationState,
        relative_pointer::RelativePointerManagerState,
        seat::WaylandFocus,
        selection::{
            data_device::DataDeviceState, primary_selection::PrimarySelectionState,
            wlr_data_control::DataControlState,
        },
        session_lock::{LockSurface, SessionLockManagerState},
        shell::{
            wlr_layer::{Layer as WlrLayer, WlrLayerShellState},
            kde::decoration::KdeDecorationState,
            xdg::{XdgShellState, decoration::XdgDecorationState},
        },
        shm::ShmState,
        single_pixel_buffer::SinglePixelBufferState,
        socket::ListeningSocketSource,
        viewporter::ViewporterState,
        xdg_activation::XdgActivationState,
        xdg_foreign::XdgForeignState,
        xwayland_keyboard_grab::XWaylandKeyboardGrabState,
        xwayland_shell::XWaylandShellState,
    },
    xwayland::{X11Wm, XWaylandClientData},
};
use tracing::{info, warn};

use crate::{
    backend::Backend,
    color::ColorManagementState,
    config::{Config, VrrMode},
    cursor::CursorManager,
    focus::KeyboardFocusTarget,
    theme::Theme,
    ui::Ui,
};

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, client_id: ClientId, reason: DisconnectReason) {
        tracing::info!(?client_id, ?reason, "Wayland client disconnected");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    Floating,
    Maximized,
    Fullscreen,
    TiledLeft,
    TiledRight,
}

/// Compositor-side bookkeeping attached to every window.
pub struct WindowState {
    pub steam_app_id: Cell<Option<u32>>,
    pub ssd: Cell<bool>,
    /// Lumen draws the title bar whatever decoration mode the client asks for.
    pub forced_ssd: Cell<bool>,
    pub mode: Cell<WindowMode>,
    /// Frame geometry to return to when leaving maximized/tiled/fullscreen.
    pub restore: Cell<Option<Rectangle<i32, Logical>>>,
    pub minimized_loc: Cell<Option<Point<i32, Logical>>>,
    pub anim: Cell<Option<crate::anim::GeoAnim>>,
    /// Keep resize callbacks flowing even under an outgoing snapshot or an
    /// occluded nested host window. The requested size and wait are bounded.
    pub resize_requested: Cell<Option<(Size<i32, Logical>, Instant)>>,
    /// Set once the window got its initial placement.
    pub placed: Cell<bool>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            steam_app_id: Cell::new(None),
            ssd: Cell::new(false),
            forced_ssd: Cell::new(false),
            mode: Cell::new(WindowMode::Floating),
            restore: Cell::new(None),
            minimized_loc: Cell::new(None),
            anim: Cell::new(None),
            resize_requested: Cell::new(None),
            placed: Cell::new(false),
        }
    }
}

pub fn wstate(window: &Window) -> &WindowState {
    window.user_data().insert_if_missing(WindowState::default);
    window.user_data().get::<WindowState>().unwrap()
}

/// Per-output settings and runtime state.
pub struct OutputState {
    pub connector: String,
    pub vrr_mode: Cell<VrrMode>,
    pub vrr_capable: Cell<bool>,
    pub vrr_active: Cell<bool>,
    pub hdr_capable: Cell<bool>,
    pub hdr_enabled: Cell<bool>,
    pub sdr_white_nits: Cell<f32>,
    /// The built-in panel's backlight, if this output has one.
    pub backlight: Option<crate::backlight::Backlight>,
    pub peak_nits: Cell<f32>,
    pub min_nits: Cell<f32>,
    pub lock_surface: RefCell<Option<LockSurface>>,
    /// HDR shaders, compiled when HDR is first enabled on this output.
    pub programs: RefCell<Option<crate::color::Programs>>,
}

impl OutputState {
    pub fn new(connector: &str, config: &Config) -> Self {
        let display = config.display(connector);
        Self {
            connector: connector.to_string(),
            vrr_mode: Cell::new(display.vrr),
            vrr_capable: Cell::new(false),
            vrr_active: Cell::new(false),
            hdr_capable: Cell::new(false),
            hdr_enabled: Cell::new(false),
            sdr_white_nits: Cell::new(display.sdr_white_nits.clamp(80.0, 600.0)),
            backlight: {
                let bl = crate::backlight::Backlight::for_connector(connector);
                if let (Some(bl), Some(level)) = (&bl, display.brightness) {
                    bl.set(level);
                }
                bl
            },
            peak_nits: Cell::new(display.peak_nits.unwrap_or(1000.0)),
            min_nits: Cell::new(0.0005),
            lock_surface: RefCell::new(None),
            programs: RefCell::new(None),
        }
    }
}

pub fn ostate(output: &Output) -> &OutputState {
    output
        .user_data()
        .get::<OutputState>()
        .expect("output without OutputState")
}

pub struct Lumen {
    pub backend: Backend,
    pub display_handle: DisplayHandle,
    pub loop_handle: LoopHandle<'static, Lumen>,
    pub loop_signal: LoopSignal,
    pub clock: Clock<Monotonic>,
    pub start_time: Instant,
    pub socket_name: OsString,
    pub config: Config,
    pub theme: Theme,

    pub workspaces: Vec<Space<Window>>,
    pub active_ws: usize,
    pub minimized: Vec<(usize, Window)>,
    /// Toplevels created but not yet mapped (waiting for their first buffer).
    pub unmapped: Vec<Window>,
    pub popups: PopupManager,
    /// Outputs in the order they were added; every workspace maps all of them.
    pub outputs: Vec<Output>,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_decoration_state: XdgDecorationState,
    pub kde_decoration_state: KdeDecorationState,
    pub layer_shell_state: WlrLayerShellState,
    pub shm_state: ShmState,
    pub dmabuf_state: DmabufState,
    pub dmabuf_global: Option<DmabufGlobal>,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Lumen>,
    pub data_device_state: DataDeviceState,
    pub primary_selection_state: PrimarySelectionState,
    pub data_control_state: DataControlState,
    pub viewporter_state: ViewporterState,
    pub xdg_activation_state: XdgActivationState,
    pub presentation_state: PresentationState,
    pub fractional_scale_state: FractionalScaleManagerState,
    pub xdg_foreign_state: XdgForeignState,
    pub keyboard_shortcuts_inhibit_state: KeyboardShortcutsInhibitState,
    pub xwayland_shell_state: XWaylandShellState,
    pub session_lock_state: SessionLockManagerState,
    pub idle_inhibit_state: IdleInhibitManagerState,
    pub syncobj_state: Option<DrmSyncobjState>,
    pub color_state: ColorManagementState,
    _single_pixel: SinglePixelBufferState,
    _fifo: FifoManagerState,
    _commit_timing: CommitTimingManagerState,
    _content_type: ContentTypeState,
    _cursor_shape: CursorShapeManagerState,

    pub seat: Seat<Lumen>,
    pub pointer: PointerHandle<Lumen>,
    pub keyboard: KeyboardHandle<Lumen>,
    pub cursor_status: CursorImageStatus,
    /// Shell hover cursors must never replace the client's cursor state.
    pub shell_cursor: Option<smithay::input::pointer::CursorIcon>,
    pub screenshot: crate::screenshot::ScreenshotState,
    pub recording: crate::recording::RecordingState,
    pub cursor: CursorManager,
    pub dnd_icon: Option<WlSurface>,
    /// The login screen, when running as the greetd greeter.
    pub greeter: Option<crate::ui::greeter::Greeter>,
    /// Set while handling a commit from a fullscreen window (VRR pacing).
    pub vrr_game_commit: bool,
    /// Volume control, on its own thread.
    pub audio: Option<crate::audio::Audio>,
    /// The administrator password dialog, and requests waiting behind it.
    pub auth: Option<crate::ui::polkit::AuthDialog>,
    pub auth_queue: std::collections::VecDeque<crate::polkit_agent::AuthRequest>,
    pub polkit_agent: Option<crate::polkit_agent::PolkitAgent>,
    pub tray: Option<crate::tray::Tray>,
    pub tray_events: Option<smithay::reexports::calloop::channel::Sender<crate::tray::TrayEvent>>,
    pub auth_results: Option<smithay::reexports::calloop::channel::Sender<(String, Result<(), String>)>>,
    /// Keycodes whose press we swallowed, so we also swallow the release.
    pub suppressed_keys: Vec<u32>,
    /// True while only the Super key is held, so a tap opens the launcher.
    pub super_tap: bool,
    pub pointer_hidden_until_motion: bool,

    pub xwm: Option<X11Wm>,
    pub xdisplay: Option<u32>,
    pub xwayland_client: Option<smithay::reexports::wayland_server::Client>,
    pub xsettingsd: Option<std::process::Child>,
    pub x11_metadata: Option<crate::handlers::x11_metadata::Worker>,

    pub ui: Ui,
    pub wallpaper_generation: u64,
    pub wallpaper_worker: Option<crate::render::wallpaper_worker::Worker>,
    pub wallpapers: std::collections::HashMap<String, crate::render::WallpaperCache>,
    pub locked: bool,
    /// Snapshots of windows animating out (closing or minimizing).
    pub ghosts: Vec<crate::anim::Ghost>,
    /// Apps started by `open_single_instance` that haven't shown a window yet.
    pub single_launches: std::collections::HashMap<String, Instant>,
    /// Snapshots taken when we asked a window to close: (id, texture, frame, when).
    pub pending_close: Vec<(usize, smithay::backend::renderer::gles::GlesTexture, Rectangle<f64, Logical>, Instant)>,
    pub last_titlebar_click: Option<(usize, Instant)>,
    pub scroll_accum: f64,
    pub notify_server: Option<crate::ui::notify::NotifyServer>,
    pub idle_inhibitors: Vec<WlSurface>,
}

impl Lumen {
    pub fn new(
        display: Display<Lumen>,
        loop_handle: LoopHandle<'static, Lumen>,
        loop_signal: LoopSignal,
        backend: Backend,
        config: Config,
    ) -> Lumen {
        let dh = display.handle();
        let clock = Clock::new();

        let source = ListeningSocketSource::new_auto().expect("failed to create wayland socket");
        let socket_name = source.socket_name().to_os_string();
        loop_handle
            .insert_source(source, |stream, _, state| {
                if let Err(err) = state
                    .display_handle
                    .insert_client(stream, Arc::new(ClientState::default()))
                {
                    warn!("failed to add wayland client: {err}");
                }
            })
            .expect("failed to init wayland socket source");
        loop_handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    // Safety: the display is never dropped while the loop runs.
                    unsafe {
                        display.get_mut().dispatch_clients(state).unwrap();
                    }
                    Ok(PostAction::Continue)
                },
            )
            .expect("failed to init wayland server source");
        info!(socket = ?socket_name, "listening on wayland socket");

        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&dh);
        // GTK3 only leaves the title bar to the desktop when this protocol says so.
        let kde_decoration_state = KdeDecorationState::new::<Self>(
            &dh,
            smithay::reexports::wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration_manager::Mode::Server,
        );
        let layer_shell_state = WlrLayerShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let primary_selection_state = PrimarySelectionState::new::<Self>(&dh);
        let data_control_state = DataControlState::new::<Self, _>(&dh, Some(&primary_selection_state), |_| true);
        let viewporter_state = ViewporterState::new::<Self>(&dh);
        let xdg_activation_state = XdgActivationState::new::<Self>(&dh);
        let presentation_state = PresentationState::new::<Self>(&dh, clock.id() as u32);
        let fractional_scale_state = FractionalScaleManagerState::new::<Self>(&dh);
        let xdg_foreign_state = XdgForeignState::new::<Self>(&dh);
        let keyboard_shortcuts_inhibit_state = KeyboardShortcutsInhibitState::new::<Self>(&dh);
        let xwayland_shell_state = XWaylandShellState::new::<Self>(&dh);
        XWaylandKeyboardGrabState::new::<Self>(&dh);
        let session_lock_state = SessionLockManagerState::new::<Self, _>(&dh, |_| true);
        let idle_inhibit_state = IdleInhibitManagerState::new::<Self>(&dh);
        let single_pixel = SinglePixelBufferState::new::<Self>(&dh);
        let fifo = FifoManagerState::new::<Self>(&dh);
        let commit_timing = CommitTimingManagerState::new::<Self>(&dh);
        let content_type = ContentTypeState::new::<Self>(&dh);
        let cursor_shape = CursorShapeManagerState::new::<Self>(&dh);
        let color_state = ColorManagementState::new(&dh);
        PointerConstraintsState::new::<Self>(&dh);
        RelativePointerManagerState::new::<Self>(&dh);
        PointerGesturesState::new::<Self>(&dh);

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&dh, backend.seat_name());
        let pointer = seat.add_pointer();
        let input = &config.input;
        let xkb = XkbConfig {
            layout: &input.keyboard_layout,
            variant: &input.keyboard_variant,
            options: input.keyboard_options.clone(),
            ..XkbConfig::default()
        };
        let keyboard = seat
            .add_keyboard(xkb, input.repeat_delay, input.repeat_rate)
            .or_else(|err| {
                warn!("invalid keyboard config ({err:?}), falling back to defaults");
                seat.add_keyboard(XkbConfig::default(), 300, 30)
            })
            .expect("failed to create keyboard");

        let theme = Theme::new(&config.appearance);
        let cursor = CursorManager::new(
            config.appearance.cursor_theme.as_deref(),
            config.appearance.cursor_size,
        );
        let ui = Ui::new(&config, &theme);
        let workspaces = (0..config.workspaces).map(|_| Space::default()).collect();

        Lumen {
            backend,
            display_handle: dh,
            loop_handle,
            loop_signal,
            clock,
            start_time: Instant::now(),
            socket_name,
            config,
            theme,
            workspaces,
            active_ws: 0,
            minimized: Vec::new(),
            unmapped: Vec::new(),
            popups: PopupManager::default(),
            outputs: Vec::new(),
            compositor_state,
            xdg_shell_state,
            xdg_decoration_state,
            kde_decoration_state,
            layer_shell_state,
            shm_state,
            dmabuf_state: DmabufState::new(),
            dmabuf_global: None,
            output_manager_state,
            seat_state,
            data_device_state,
            primary_selection_state,
            data_control_state,
            viewporter_state,
            xdg_activation_state,
            presentation_state,
            fractional_scale_state,
            xdg_foreign_state,
            keyboard_shortcuts_inhibit_state,
            xwayland_shell_state,
            session_lock_state,
            idle_inhibit_state,
            syncobj_state: None,
            color_state,
            _single_pixel: single_pixel,
            _fifo: fifo,
            _commit_timing: commit_timing,
            _content_type: content_type,
            _cursor_shape: cursor_shape,
            seat,
            pointer,
            keyboard,
            cursor_status: CursorImageStatus::default_named(),
            shell_cursor: None,
            screenshot: crate::screenshot::ScreenshotState::default(),
            recording: crate::recording::RecordingState::default(),
            cursor,
            dnd_icon: None,
            greeter: None,
            vrr_game_commit: false,
            audio: None,
            auth: None,
            auth_queue: Default::default(),
            polkit_agent: None,
            tray: None,
            tray_events: None,
            auth_results: None,
            suppressed_keys: Vec::new(),
            super_tap: false,
            pointer_hidden_until_motion: false,
            xwm: None,
            xdisplay: None,
            xwayland_client: None,
            xsettingsd: None,
            x11_metadata: None,
            ui,
            wallpapers: Default::default(),
            wallpaper_generation: 0,
            wallpaper_worker: None,
            locked: false,
            ghosts: Vec::new(),
            single_launches: Default::default(),
            pending_close: Vec::new(),
            last_titlebar_click: None,
            scroll_accum: 0.0,
            notify_server: None,
            idle_inhibitors: Vec::new(),
        }
    }

    pub fn space(&self) -> &Space<Window> {
        &self.workspaces[self.active_ws]
    }

    pub fn space_mut(&mut self) -> &mut Space<Window> {
        &mut self.workspaces[self.active_ws]
    }

    /// Finds the window owning `surface` (its root toplevel surface) in any workspace.
    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<(usize, Window)> {
        self.workspaces.iter().enumerate().find_map(|(i, space)| {
            space
                .elements()
                .find(|w| w.wl_surface().is_some_and(|s| &*s == surface))
                .map(|w| (i, w.clone()))
        })
    }

    pub fn workspace_of(&self, window: &Window) -> Option<usize> {
        self.workspaces
            .iter()
            .position(|space| space.elements().any(|w| w == window))
    }

    pub fn output_for_window(&self, window: &Window) -> Option<Output> {
        let ws = self.workspace_of(window)?;
        let space = &self.workspaces[ws];
        space
            .outputs_for_element(window)
            .into_iter()
            .filter(|output| self.outputs.contains(output))
            .next()
            .or_else(|| self.outputs.first().cloned())
    }

    pub fn output_geometry(&self, output: &Output) -> Option<Rectangle<i32, Logical>> {
        self.space().output_geometry(output)
    }

    pub fn output_under(&self, pos: Point<f64, Logical>) -> Option<Output> {
        self.space()
            .output_under(pos)
            .next()
            .cloned()
            .or_else(|| self.outputs.first().cloned())
    }

    /// The area windows may occupy: the output minus the bar and any
    /// exclusive layer-shell zones.
    pub fn work_area(&self, output: &Output) -> Rectangle<i32, Logical> {
        let geo = self.output_geometry(output).unwrap_or_default();
        let map = layer_map_for_output(output);
        let zone = map.non_exclusive_zone();
        let mut area = Rectangle::new(geo.loc + zone.loc, zone.size);
        // At fractional scales smithay sizes the layer map with `round` but the
        // output with `ceil` (1920px / 1.75 = 1097 vs 1098), leaving a 1px
        // column the pointer can reach that no maximized window covers, so the
        // top-right Close corner missed. Snap such rounding gaps to the edge.
        let right_gap = (geo.loc.x + geo.size.w) - (area.loc.x + area.size.w);
        if right_gap == 1 {
            area.size.w += right_gap;
        }
        let bar = crate::ui::BAR_HEIGHT;
        let bottom_gap = (geo.loc.y + geo.size.h) - (area.loc.y + area.size.h);
        if bottom_gap < bar {
            area.size.h -= bar - bottom_gap;
        }
        area
    }

    /// The fullscreen window currently shown on `output`, if any.
    pub fn fullscreen_window(&self, output: &Output) -> Option<Window> {
        let space = self.space();
        // The topmost window on the output, if it is fullscreen.
        space
            .elements()
            .rev()
            .find(|w| space.outputs_for_element(w).contains(output))
            .filter(|w| wstate(w).mode.get() == WindowMode::Fullscreen)
            .cloned()
    }

    pub fn focused_window(&self) -> Option<Window> {
        match self.keyboard.current_focus()? {
            KeyboardFocusTarget::Window(w) => Some(w),
            _ => None,
        }
    }

    pub fn layer_surface_under(
        &self,
        output: &Output,
        layers: &[WlrLayer],
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let geo = self.output_geometry(output)?;
        let map = layer_map_for_output(output);
        for layer in layers {
            if let Some(surface) = map.layer_under(*layer, pos - geo.loc.to_f64()) {
                let layer_geo = map.layer_geometry(surface).unwrap();
                let local = pos - geo.loc.to_f64() - layer_geo.loc.to_f64();
                if let Some((s, p)) = surface.surface_under(local, WindowSurfaceType::ALL) {
                    return Some((s, (p + layer_geo.loc + geo.loc).to_f64()));
                }
            }
        }
        None
    }

    pub fn queue_redraw_all(&mut self) {
        for output in self.outputs.clone() {
            self.queue_redraw(&output);
        }
    }

    pub fn queue_redraw(&mut self, output: &Output) {
        let output = output.clone();
        crate::backend::queue_redraw(self, &output);
    }

    /// Redraw every output a surface is visible on (or all of them, which is cheap
    /// because rendering is damage-tracked).
    pub fn queue_redraw_for_surface(&mut self, _surface: &WlSurface) {
        self.queue_redraw_all();
    }

    pub fn frame_duration(output: &Output) -> Duration {
        output
            .current_mode()
            .map(|mode| Duration::from_secs_f64(1000.0 / mode.refresh.max(1) as f64))
            .unwrap_or(Duration::from_millis(16))
    }

    pub fn is_xwayland_client(&self, surface: &WlSurface) -> bool {
        surface
            .client()
            .is_some_and(|c| c.get_data::<XWaylandClientData>().is_some())
    }
}

delegate_dispatch2!(Lumen);
