use std::{os::fd::OwnedFd, process::Stdio};

use smithay::{
    desktop::Window,
    utils::{Logical, Rectangle},
    wayland::{
        selection::{
            SelectionTarget,
            data_device::{
                clear_data_device_selection, current_data_device_selection_userdata,
                request_data_device_client_selection, set_data_device_selection,
            },
            primary_selection::{
                clear_primary_selection, current_primary_selection_userdata, request_primary_client_selection,
                set_primary_selection,
            },
        },
        xwayland_keyboard_grab::XWaylandKeyboardGrabHandler,
        xwayland_shell::{XWaylandShellHandler, XWaylandShellState},
    },
    xwayland::{
        X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
        xwm::{Reorder, ResizeEdge as X11ResizeEdge, WmWindowType, XwmId},
    },
};
use tracing::{error, info, warn};

use crate::{
    focus::KeyboardFocusTarget,
    shell::grabs::ResizeEdge,
    state::{Lumen, WindowMode, wstate},
};

impl Lumen {
    pub fn start_xwayland(&mut self) {
        let spawn = XWayland::spawn(
            &self.display_handle,
            None,
            std::iter::empty::<(String, String)>(),
            std::iter::empty::<String>(),
            true,
            Stdio::null(),
            Stdio::null(),
            |_| (),
        );
        let (xwayland, client) = match spawn {
            Ok(x) => x,
            Err(err) => {
                warn!("failed to start Xwayland, X11 apps won't work: {err}");
                return;
            }
        };
        // Scale before Xwayland binds any output, so RandR starts out right.
        let scale = self.xwayland_scale();
        smithay::wayland::compositor::CompositorHandler::client_compositor_state(self, &client).set_client_scale(scale);
        let dh = self.display_handle.clone();
        let res = self.loop_handle.insert_source(xwayland, move |event, _, state| match event {
            XWaylandEvent::Ready {
                x11_socket,
                display_number,
            } => {
                let wm = match X11Wm::start_wm(state.loop_handle.clone(), &dh, x11_socket, client.clone()) {
                    Ok(wm) => wm,
                    Err(err) => {
                        error!("failed to attach the X11 window manager: {err}");
                        return;
                    }
                };
                state.xwm = Some(wm);
                state.xdisplay = Some(display_number);
                state.xwayland_client = Some(client.clone());
                let x_display = format!(":{display_number}");
                // Safety: set during startup while only the main thread touches env.
                unsafe { std::env::set_var("DISPLAY", &x_display) };
                crate::session::export_environment(&["DISPLAY"]);
                info!(display = x_display, "Xwayland ready");
                state.apply_xwayland_scale();
                state.start_x11_metadata(x_display);
            }
            XWaylandEvent::Error => warn!("Xwayland crashed on startup"),
        });
        if let Err(err) = res {
            error!("failed to insert Xwayland source: {err}");
        }
    }

    fn xwayland_scale(&self) -> f64 {
        if self.config.xwayland_native_scaling {
            self.outputs.iter().map(|o| o.current_scale().fractional_scale()).fold(1.0, f64::max)
        } else {
            1.0
        }
    }

    /// Lets X11 apps render at the output's real resolution: Xwayland's buffers
    /// are treated as `scale`× and toolkits are told the matching DPI.
    pub fn apply_xwayland_scale(&mut self) {
        let Some(client) = self.xwayland_client.clone() else { return };
        let scale = self.xwayland_scale();
        smithay::wayland::compositor::CompositorHandler::client_compositor_state(self, &client).set_client_scale(scale);
        // Re-announce the outputs so Xwayland's RandR (what Wine/Proton and other
        // X11 games read) reports the real resolution, e.g. 3840x2160 not 1920x1080.
        for output in self.outputs.clone() {
            output.change_current_state(None, None, None, None);
        }
        let dpi = (96.0 * scale).round() as u32;

        // Cursor at the matching size.
        // Xwayland's root cursor is already in physical pixels. Use the exact
        // fractional output size so X11 and Wayland clients see one cursor
        // size instead of a ceil-rounded, oversized cursor.
        let cursor_size = (self.cursor.size as f64 * scale).round().max(1.0) as u32;
        let buffer_image = self.cursor.default_image_size(cursor_size);
        if let Some(wm) = self.xwm.as_mut() {
            let _ = wm.set_cursor(
                &buffer_image.pixels_rgba,
                (buffer_image.width as u16, buffer_image.height as u16).into(),
                (buffer_image.xhot as u16, buffer_image.yhot as u16).into(),
            );
        }

        let Some(display) = self.xdisplay.map(|d| format!(":{d}")) else { return };
        // Xft.dpi: Chromium/Electron, Qt and many others read this.
        if let Ok(mut child) = std::process::Command::new("xrdb")
            .args(["-merge", "-"])
            .env("DISPLAY", &display)
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            use std::io::Write;
            if let Some(stdin) = child.stdin.as_mut() {
                let _ = writeln!(stdin, "Xft.dpi: {dpi}\nXcursor.size: {cursor_size}\nXcursor.theme: {}", self.cursor.theme_name.replace(['\n', '\r'], ""));
            }
            drop(child.stdin.take());
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        // XSETTINGS: GTK reads its scale factor here.
        if let Some(mut old) = self.xsettingsd.take() {
            let _ = old.kill();
            let _ = old.wait();
        }
        let conf = crate::config::state_dir().join("xsettingsd.conf");
        let int_scale = scale.floor().max(1.0) as u32;
        let cursor_theme = self.cursor.theme_name.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], "");
        let _ = std::fs::write(
            &conf,
            format!(
                "Xft/DPI {}\nGdk/WindowScalingFactor {int_scale}\nGdk/UnscaledDPI {}\nGtk/CursorThemeName \"{cursor_theme}\"\nGtk/CursorThemeSize {cursor_size}\n",
                (96.0 * scale * 1024.0).round() as u32,
                (96.0 * scale / int_scale as f64 * 1024.0).round() as u32,
            ),
        );
        self.xsettingsd = std::process::Command::new("xsettingsd")
            .arg("-c")
            .arg(&conf)
            .env("DISPLAY", &display)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
        // Steam and Qt 5 need explicit hints; harmless for Wayland-native apps.
        let steam = if scale > 1.0 { format!("{scale}") } else { "1".into() };
        // Safety: main thread; children spawned later inherit these.
        unsafe {
            std::env::set_var("STEAM_FORCE_DESKTOPUI_SCALING", &steam);
            std::env::set_var("QT_ENABLE_HIGHDPI_SCALING", "1");
        }
        crate::session::export_environment(&["STEAM_FORCE_DESKTOPUI_SCALING", "QT_ENABLE_HIGHDPI_SCALING"]);
        info!(scale, dpi, "Xwayland scaling applied");
    }

    fn x11_window(&self, surface: &X11Surface) -> Option<(usize, Window)> {
        self.workspaces.iter().enumerate().find_map(|(i, space)| {
            space
                .elements()
                .find(|w| w.x11_surface() == Some(surface))
                .map(|w| (i, w.clone()))
        })
    }
}

impl XWaylandShellHandler for Lumen {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.xwayland_shell_state
    }
}

impl XWaylandKeyboardGrabHandler for Lumen {
    fn keyboard_focus_for_xsurface(
        &self,
        surface: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
    ) -> Option<KeyboardFocusTarget> {
        if self.locked { return None; }
        self.window_for_surface(surface)
            .filter(|(_, w)| self.focused_window().as_ref() == Some(w))
            .map(|(_, w)| KeyboardFocusTarget::Window(w))
    }
}

/// Whether Lumen draws the title bar of a managed X11 window. Fullscreen windows
/// never show it. Proton and Wine games turn their decorations off for fullscreen
/// and may leave them off, so a windowed game always gets one. Other apps that
/// ask for no decorations, such as Steam, draw their own title bar.
fn wants_titlebar(class: &str, window_type: Option<WmWindowType>, client_decorated: bool) -> bool {
    let class = class.to_ascii_lowercase();
    let game = class.starts_with("steam_app_") || (class.ends_with(".exe") && class != "steamwebhelper.exe");
    let plain_window = matches!(window_type, None | Some(WmWindowType::Normal));
    !client_decorated || (game && plain_window)
}

fn surface_wants_titlebar(surface: &X11Surface) -> bool {
    wants_titlebar(&surface.class(), surface.window_type(), surface.is_decorated())
}

#[cfg(test)]
mod titlebar_tests {
    use super::{WmWindowType, wants_titlebar};

    #[test]
    fn windowed_games_always_get_a_title_bar() {
        assert!(wants_titlebar("steam_app_1245620", None, true));
        assert!(wants_titlebar("steam_app_1245620", Some(WmWindowType::Normal), true));
        assert!(wants_titlebar("game.exe", Some(WmWindowType::Normal), true));
        assert!(!wants_titlebar("steam_app_1245620", Some(WmWindowType::Splash), true));
    }

    #[test]
    fn apps_that_draw_their_own_title_bar_keep_it() {
        for class in ["steam", "steamwebhelper", "steamwebhelper.exe", "discord"] {
            assert!(!wants_titlebar(class, Some(WmWindowType::Normal), true), "{class}");
            assert!(wants_titlebar(class, Some(WmWindowType::Normal), false), "{class}");
        }
    }
}

impl Lumen {
    /// Applies a change to a mapped window's decoration hints or class.
    fn sync_x11_titlebar(&mut self, surface: &X11Surface, window: &Window) {
        let wanted = surface_wants_titlebar(surface);
        let st = wstate(window);
        if st.ssd.replace(wanted) == wanted {
            return;
        }
        match st.mode.get() {
            WindowMode::Fullscreen => {}
            WindowMode::Floating => {
                // The client stays where it is and the bar goes above it, so keep the bar on screen.
                if let (Some(ws), Some(frame), Some(output)) = (self.workspace_of(window), self.frame_rect(window), self.output_for_window(window)) {
                    let top = self.work_area(&output).loc.y;
                    if frame.loc.y < top && let Some(loc) = self.workspaces[ws].element_location(window) {
                        let loc = loc + smithay::utils::Point::from((0, top - frame.loc.y));
                        self.workspaces[ws].map_element(window.clone(), loc, false);
                        let _ = surface.configure(Rectangle::new(loc, window.geometry().size) + surface.frame_extents());
                    }
                }
            }
            // Maximized and tiled windows keep their frame, so the client has to make room.
            mode => self.set_window_mode(window, mode),
        }
        self.queue_redraw_all();
    }
}

impl XwmHandler for Lumen {
    fn xwm_state(&mut self, _xwm: XwmId) -> &mut X11Wm {
        self.xwm.as_mut().expect("xwm event without xwm")
    }

    fn new_window(&mut self, _xwm: XwmId, _window: X11Surface) {}
    fn new_override_redirect_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn map_window_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        // A window that asks to be mapped wants to be seen; a hidden flag left over
        // from an earlier minimize would map it Iconic and it would never appear.
        let _ = surface.set_hidden(false);
        if let Err(err) = surface.set_mapped(true) {
            warn!("failed to map X11 window: {err}");
            return;
        }
        info!(class = surface.class(), title = surface.title(), window_type = ?surface.window_type(),
            transient = surface.is_transient_for().is_some(), "X11 window mapping");
        if crate::shell::is_x11_popup(&surface) {
            if let Some(xwm) = self.xwm.as_mut() {
                let _ = xwm.raise_window(&surface);
            }
            self.mapped_override_redirect_window(_xwm, surface);
            return;
        }
        let window = Window::new_x11_window(surface.clone());
        wstate(&window).ssd.set(surface_wants_titlebar(&surface));
        if surface.is_fullscreen() {
            wstate(&window).mode.set(WindowMode::Fullscreen);
        }
        self.map_new_window(window.clone());
        self.refresh_x11_metadata(&window);
    }

    fn property_notify(&mut self, _xwm: XwmId, surface: X11Surface, property: smithay::xwayland::xwm::WmWindowProperty) {
        use smithay::xwayland::xwm::WmWindowProperty as Property;
        if matches!(property, Property::MotifHints | Property::Class | Property::WindowType)
            && let Some((_, window)) = self.x11_window(&surface) {
            self.sync_x11_titlebar(&surface, &window);
        }
        if self.x11_metadata.as_ref().is_some_and(|worker| worker.watches(&property))
            && let Some((_, window)) = self.x11_window(&surface) {
            self.refresh_x11_metadata(&window);
        }
    }

    fn mapped_override_redirect_window(&mut self, _xwm: XwmId, surface: X11Surface) {
        // Menus and tooltips position themselves.
        let loc = (surface.last_configure() - surface.frame_extents()).loc;
        let window = Window::new_x11_window(surface);
        wstate(&window).placed.set(true);
        self.space_mut().map_element(window, loc, false);
        self.queue_redraw_all();
    }

    fn unmapped_window(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((ws, window)) = self.x11_window(&surface) {
            self.cancel_x11_resize(&window);
            if !crate::shell::is_x11_popup(&surface) {
                self.push_ghost(&window, crate::anim::GhostKind::Close, crate::anim::CLOSE);
            }
            self.workspaces[ws].unmap_elem(&window);
            self.after_window_removed(&window);
        }
        self.minimized.retain(|(_, w)| w.x11_surface() != Some(&surface));
        if !surface.is_override_redirect() {
            // Withdrawn windows carry no minimized state (EWMH); Steam withdraws its
            // window while minimized when a game starts, then remaps it later.
            let _ = surface.set_hidden(false);
            let _ = surface.set_mapped(false);
        }
        self.queue_redraw_all();
    }

    fn destroyed_window(&mut self, _xwm: XwmId, _surface: X11Surface) {}

    fn configure_request(
        &mut self,
        _xwm: XwmId,
        surface: X11Surface,
        x: Option<i32>,
        y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
        _reorder: Option<Reorder>,
    ) {
        // Start from the compositor's last configure, not the last committed
        // buffer. Steam can lag one or more frames behind a resize request.
        let mut geo = surface.last_configure();
        let managed = self.x11_window(&surface);
        if let Some((_, window)) = &managed
            && self.x11_resize_configure_request(window)
        {
            // Keep compositor geometry authoritative. Smithay sends the
            // synthetic ConfigureNotify after this callback returns.
            return;
        }
        // Menus and tooltips place themselves, even after they're mapped.
        let managed = managed.filter(|_| !crate::shell::is_x11_popup(&surface));
        if let Some(w) = w {
            geo.size.w = w as i32;
        }
        if let Some(h) = h {
            geo.size.h = h as i32;
        }
        // Unmapped windows may pick their own position; mapped ones are ours to place.
        if managed.is_none() {
            if let Some(x) = x {
                geo.loc.x = x;
            }
            if let Some(y) = y {
                geo.loc.y = y;
            }
        } else if let Some((ws, window)) = &managed {
            // Old-style fullscreen: asking for exactly a whole monitor at its
            // origin, without the fullscreen hint (older games, some Wine
            // titles). Steam's desktop shell also does this while laying out
            // its UI, so keep the shell a normal managed window; Proton game
            // classes (steam_app_*) still take this compatibility path.
            let class = surface.class().to_ascii_lowercase();
            let steam_shell = matches!(class.as_str(), "steam" | "steamwebhelper" | "steamwebhelper.exe");
            if let (Some(x), Some(y)) = (x, y) {
                let want = Rectangle::new((x, y).into(), geo.size);
                if !steam_shell
                    && self.outputs.iter().filter_map(|o| self.output_geometry(o)).any(|o| o == want)
                    && wstate(window).mode.get() != WindowMode::Fullscreen
                {
                    let window = window.clone();
                    self.set_window_mode(&window, WindowMode::Fullscreen);
                    return;
                }
            }
            if wstate(window).mode.get() != WindowMode::Floating {
                // Not the app's call while maximized/fullscreen, but X11 apps
                // still expect a reply: restate where the window actually is.
                if let Some(loc) = self.workspaces[*ws].element_location(window) {
                    // X11 geometry is client geometry. The compositor owns the
                    // frame location and mode, so ignore the requested size
                    // and answer with the size we last configured instead of
                    // letting Steam or a game fight the fullscreen layout.
                    let mut current = surface.last_configure();
                    let extents = surface.frame_extents();
                    current.loc = loc - smithay::utils::Point::from((extents.left, extents.top));
                    let _ = surface.configure(current);
                }
                return;
            }
            if let Some(loc) = self.workspaces[*ws].element_location(window) {
                let extents = surface.frame_extents();
                geo.loc = loc - smithay::utils::Point::from((extents.left, extents.top));
            }
        }
        let _ = surface.configure(geo);
    }

    fn configure_notify(
        &mut self,
        _xwm: XwmId,
        surface: X11Surface,
        geometry: Rectangle<i32, Logical>,
        _above: Option<u32>,
    ) {
        if let Some((ws, window)) = self.x11_window(&surface) {
            // Only override-redirect surfaces own their position. The
            // compositor is the window manager for every managed X11 window,
            // including Steam while it is being dragged or snapped. Steam can
            // emit ConfigureNotify with (0, 0) during that transition; using
            // it here would make the window jump to the top-left corner.
            if crate::shell::is_x11_popup(&surface) {
                let loc = (geometry - surface.frame_extents()).loc;
                self.workspaces[ws].map_element(window, loc, false);
                self.queue_redraw_all();
            }
        }
    }

    fn maximize_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((_, window)) = self.x11_window(&surface) {
            self.cancel_x11_resize(&window);
            self.set_window_mode(&window, WindowMode::Maximized);
        }
    }

    fn unmaximize_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((_, window)) = self.x11_window(&surface) {
            self.cancel_x11_resize(&window);
            self.set_window_mode(&window, WindowMode::Floating);
        }
    }

    fn fullscreen_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((_, window)) = self.x11_window(&surface) {
            self.cancel_x11_resize(&window);
            self.set_window_mode(&window, WindowMode::Fullscreen);
        }
    }

    fn unfullscreen_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((_, window)) = self.x11_window(&surface) {
            self.cancel_x11_resize(&window);
            self.set_window_mode(&window, WindowMode::Floating);
        }
    }

    fn minimize_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((_, window)) = self.x11_window(&surface) {
            self.cancel_x11_resize(&window);
            self.minimize_window(&window);
        }
    }

    fn unminimize_request(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some(window) = self.minimized.iter().map(|(_, w)| w).find(|w| w.x11_surface() == Some(&surface)).cloned() {
            self.activate_window(&window);
        }
    }

    fn resize_request(&mut self, _xwm: XwmId, surface: X11Surface, _button: u32, edges: X11ResizeEdge) {
        if let Some((_, window)) = self.x11_window(&surface) {
            let seat = self.seat.clone();
            self.start_resize(&seat, &window, ResizeEdge::from(edges), None);
        }
    }

    fn sync_request_timeout(&mut self, _xwm: XwmId, surface: X11Surface) {
        if let Some((_, window)) = self.x11_window(&surface) {
            self.x11_resize_sync_timeout(&window);
        }
    }

    fn move_request(&mut self, _xwm: XwmId, surface: X11Surface, _button: u32) {
        if let Some((_, window)) = self.x11_window(&surface) {
            let seat = self.seat.clone();
            self.start_move(&seat, &window, None);
        }
    }

    fn active_window_request(
        &mut self,
        _xwm: XwmId,
        surface: X11Surface,
        _timestamp: u32,
        _currently_active: Option<X11Surface>,
    ) {
        if let Some(window) = self.minimized.iter().map(|(_, w)| w).find(|w| w.x11_surface() == Some(&surface)).cloned() {
            self.activate_window(&window);
        } else if let Some((ws, window)) = self.x11_window(&surface) {
            if ws != self.active_ws {
                self.switch_workspace(ws);
            }
            self.focus_window(Some(&window));
        }
    }

    fn allow_selection_access(&mut self, xwm: XwmId, _selection: SelectionTarget) -> bool {
        matches!(
            self.keyboard.current_focus(),
            Some(KeyboardFocusTarget::Window(w)) if w.x11_surface().and_then(|s| s.xwm_id()) == Some(xwm)
        )
    }

    fn send_selection(&mut self, _xwm: XwmId, selection: SelectionTarget, mime_type: String, fd: OwnedFd) {
        let res = match selection {
            SelectionTarget::Clipboard => {
                request_data_device_client_selection(&self.seat, mime_type, fd).map_err(|e| format!("{e:?}"))
            }
            SelectionTarget::Primary => {
                request_primary_client_selection(&self.seat, mime_type, fd).map_err(|e| format!("{e:?}"))
            }
        };
        if let Err(err) = res {
            warn!(err, "failed to forward selection to Xwayland");
        }
    }

    fn new_selection(&mut self, _xwm: XwmId, selection: SelectionTarget, mime_types: Vec<String>) {
        match selection {
            SelectionTarget::Clipboard => {
                set_data_device_selection(&self.display_handle, &self.seat, mime_types, ());
            }
            SelectionTarget::Primary => {
                set_primary_selection(&self.display_handle, &self.seat, mime_types, ());
            }
        }
    }

    fn cleared_selection(&mut self, _xwm: XwmId, selection: SelectionTarget) {
        match selection {
            SelectionTarget::Clipboard => {
                if current_data_device_selection_userdata(&self.seat).is_some() {
                    clear_data_device_selection(&self.display_handle, &self.seat)
                }
            }
            SelectionTarget::Primary => {
                if current_primary_selection_userdata(&self.seat).is_some() {
                    clear_primary_selection(&self.display_handle, &self.seat)
                }
            }
        }
    }

    fn disconnected(&mut self, _xwm: XwmId) {
        warn!("Xwayland disconnected");
        self.xwm = None;
    }
}
