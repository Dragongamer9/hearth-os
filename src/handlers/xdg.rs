use smithay::{
    desktop::{
        PopupKeyboardGrab, PopupKind, PopupPointerGrab, PopupUngrabStrategy, Window, find_popup_root_surface,
        get_popup_toplevel_coords, layer_map_for_output,
    },
    input::{Seat, pointer::Focus},
    output::Output,
    reexports::{
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
            shell::server::xdg_toplevel,
        },
        wayland_server::{
            Resource,
            WEnum,
            protocol::{wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
        },
        wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration::{
            Mode as KdeMode, OrgKdeKwinServerDecoration,
        },
    },
    utils::Serial,
    wayland::{
        seat::WaylandFocus,
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
            decoration::XdgDecorationHandler,
        },
        shell::kde::decoration::{KdeDecorationHandler, KdeDecorationState},
        xdg_activation::{XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData},
    },
};
use tracing::warn;

use crate::{
    focus::KeyboardFocusTarget,
    shell::grabs::ResizeEdge,
    state::{Lumen, WindowMode, wstate},
};

impl XdgShellHandler for Lumen {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let gtk4 = surface.wl_surface().client()
            .and_then(|client| client.get_credentials(&self.display_handle).ok())
            .is_some_and(|credentials| uses_gtk4(credentials.pid));
        let window = Window::new_wayland_window(surface);
        if gtk4 {
            wstate(&window).forced_ssd.set(true);
            wstate(&window).ssd.set(true);
        }
        // Mapped on its first buffer commit (see `CompositorHandler::commit`).
        self.unmapped.push(window);
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.unmapped
            .retain(|w| w.toplevel().is_some_and(|t| t != &surface));
        if let Some((ws, window)) = self.window_for_surface(surface.wl_surface()) {
            self.unmap_window(ws, &window);
        }
        self.minimized
            .retain(|(_, w)| w.toplevel().is_some_and(|t| t != &surface));
        self.ui.mark_dirty();
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(err) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            warn!("failed to track popup: {err}");
        }
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    fn grab(&mut self, surface: PopupSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(seat) = Seat::<Lumen>::from_resource(&seat) else {
            return;
        };
        let kind = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        let root_target = if let Some((_, window)) = self.window_for_surface(&root) {
            KeyboardFocusTarget::Window(window)
        } else if let Some(layer) = self.outputs.iter().find_map(|o| {
            layer_map_for_output(o)
                .layer_for_surface(&root, smithay::desktop::WindowSurfaceType::TOPLEVEL)
                .cloned()
        }) {
            KeyboardFocusTarget::Layer(layer)
        } else {
            return;
        };
        let Ok(mut grab) = self.popups.grab_popup(root_target, kind, &seat, serial) else {
            return;
        };
        if let Some(keyboard) = seat.get_keyboard() {
            if keyboard.is_grabbed()
                && !(keyboard.has_grab(serial) || keyboard.has_grab(grab.previous_serial().unwrap_or(serial)))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            keyboard.set_focus(self, grab.current_grab(), serial);
            keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(pointer) = seat.get_pointer() {
            if pointer.is_grabbed()
                && !(pointer.has_grab(serial)
                    || pointer.has_grab(grab.previous_serial().unwrap_or_else(|| grab.serial())))
            {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
    }

    fn move_request(&mut self, surface: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(seat) = Seat::<Lumen>::from_resource(&seat) else {
            return;
        };
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            self.start_move(&seat, &window, Some(serial));
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        seat: wl_seat::WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        let Some(seat) = Seat::<Lumen>::from_resource(&seat) else {
            return;
        };
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            self.start_resize(&seat, &window, ResizeEdge::from(edges), Some(serial));
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            self.set_window_mode(&window, WindowMode::Maximized);
        } else {
            surface.with_pending_state(|s| s.states.set(xdg_toplevel::State::Maximized));
            if surface.is_initial_configure_sent() {
                surface.send_configure();
            }
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            self.set_window_mode(&window, WindowMode::Floating);
        } else {
            surface.with_pending_state(|s| s.states.unset(xdg_toplevel::State::Maximized));
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, output: Option<WlOutput>) {
        let output = output.as_ref().and_then(Output::from_resource);
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            if let Some(output) = output {
                self.move_window_to_output(&window, &output);
            }
            self.set_window_mode(&window, WindowMode::Fullscreen);
        } else if let Some(window) = self
            .unmapped
            .iter()
            .find(|w| w.toplevel() == Some(&surface))
            .cloned()
        {
            // Applied when the window maps.
            wstate(&window).mode.set(WindowMode::Fullscreen);
            let output = output.or_else(|| self.outputs.first().cloned());
            if let Some(geo) = output.and_then(|o| self.output_geometry(&o)) {
                surface.with_pending_state(|s| {
                    s.states.set(xdg_toplevel::State::Fullscreen);
                    s.size = Some(geo.size);
                });
            }
            if surface.is_initial_configure_sent() {
                surface.send_configure();
            }
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            self.set_window_mode(&window, WindowMode::Floating);
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some((_, window)) = self.window_for_surface(surface.wl_surface()) {
            self.minimize_window(&window);
        }
    }

    fn title_changed(&mut self, _surface: ToplevelSurface) {
        self.ui.mark_dirty();
    }

    fn app_id_changed(&mut self, _surface: ToplevelSurface) {
        self.ui.mark_dirty();
    }
}

impl Lumen {
    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Ok(root) = find_popup_root_surface(&kind) else {
            return;
        };
        // Popups of windows are kept inside the output the window is on; popups of
        // layer surfaces inside that layer's output.
        let (target_origin, output) = if let Some((ws, window)) = self.window_for_surface(&root) {
            let Some(loc) = self.workspaces[ws].element_location(&window) else {
                return;
            };
            let Some(output) = self.output_for_window(&window) else {
                return;
            };
            (loc, output)
        } else if let Some((output, layer_geo)) = self.outputs.iter().find_map(|o| {
            let map = layer_map_for_output(o);
            let layer = map.layer_for_surface(&root, smithay::desktop::WindowSurfaceType::TOPLEVEL)?;
            Some((o.clone(), map.layer_geometry(layer)?))
        }) {
            let Some(out_geo) = self.output_geometry(&output) else {
                return;
            };
            (out_geo.loc + layer_geo.loc, output)
        } else {
            return;
        };
        let Some(mut target) = self.output_geometry(&output) else {
            return;
        };
        target.loc -= get_popup_toplevel_coords(&kind);
        target.loc -= target_origin;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }
}

/// libadwaita apps can't turn off their own title bars. lumen-gtk-theme hides the
/// buttons those bars draw for every GTK 4 app, Flatpaks included, so Lumen has to
/// provide the title bar for all of them.
fn uses_gtk4(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/maps")).is_ok_and(|maps| maps_have_gtk4(&maps))
}

fn maps_have_gtk4(maps: &str) -> bool {
    maps.lines().any(|line| line.rsplit('/').next().is_some_and(|file| file.starts_with("libgtk-4.so")))
}

#[cfg(test)]
mod gtk4_tests {
    use super::maps_have_gtk4;

    #[test]
    fn finds_gtk4_in_host_and_flatpak_paths() {
        assert!(maps_have_gtk4("7f0-7f1 r--p 0 00:1 2 /usr/lib/libgtk-4.so.1.2400.1\n"));
        assert!(maps_have_gtk4("a\n7f0-7f1 r--p 0 00:1 2 /usr/lib/x86_64-linux-gnu/libgtk-4.so.1\n"));
        assert!(!maps_have_gtk4("7f0-7f1 r--p 0 00:1 2 /usr/lib/libgtk-3.so.0\n7f1-7f2 r--p 0 00:0 0 [heap]\n"));
    }
}

impl XdgDecorationHandler for Lumen {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        // Default to client-side; clients that ask for server-side get our title bar.
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(DecorationMode::ClientSide);
        });
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: DecorationMode) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(mode);
        });
        self.update_ssd(&toplevel, mode == DecorationMode::ServerSide);
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(DecorationMode::ClientSide);
        });
        self.update_ssd(&toplevel, false);
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }
}

impl KdeDecorationHandler for Lumen {
    fn kde_decoration_state(&self) -> &KdeDecorationState {
        &self.kde_decoration_state
    }

    fn request_mode(&mut self, surface: &WlSurface, decoration: &OrgKdeKwinServerDecoration, mode: WEnum<KdeMode>) {
        let WEnum::Value(mode) = mode else { return };
        decoration.mode(mode);
        let toplevel = self.window_for_surface(surface).and_then(|(_, w)| w.toplevel().cloned())
            .or_else(|| self.unmapped.iter().filter_map(|w| w.toplevel()).find(|t| t.wl_surface() == surface).cloned());
        if let Some(toplevel) = toplevel {
            self.update_ssd(&toplevel, mode == KdeMode::Server);
        }
    }
}

impl Lumen {
    fn update_ssd(&mut self, toplevel: &ToplevelSurface, ssd: bool) {
        let window = self
            .window_for_surface(toplevel.wl_surface())
            .map(|(_, w)| w)
            .or_else(|| {
                self.unmapped
                    .iter()
                    .find(|w| w.toplevel() == Some(toplevel))
                    .cloned()
            });
        if let Some(window) = window {
            let st = wstate(&window);
            st.ssd.set(ssd || st.forced_ssd.get());
            self.queue_redraw_all();
        }
    }
}

impl XdgActivationHandler for Lumen {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.xdg_activation_state
    }

    fn token_created(&mut self, _token: XdgActivationToken, data: XdgActivationTokenData) -> bool {
        // Only grant tokens requested while the client had recent input focus.
        let Some((serial, seat)) = data.serial else {
            return false;
        };
        Seat::<Lumen>::from_resource(&seat) == Some(self.seat.clone())
            && self
                .keyboard
                .last_enter()
                .is_some_and(|last| serial.is_no_older_than(&last))
    }

    fn request_activation(&mut self, _token: XdgActivationToken, data: XdgActivationTokenData, surface: smithay::reexports::wayland_server::protocol::wl_surface::WlSurface) {
        if data.timestamp.elapsed().as_secs() >= 10 {
            return;
        }
        if let Some((ws, window)) = self.window_for_surface(&surface) {
            if ws != self.active_ws {
                self.switch_workspace(ws);
            }
            self.focus_window(Some(&window));
        }
    }
}

pub fn window_title(window: &Window) -> String {
    use smithay::wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData};
    if let Some(x11) = window.x11_surface() {
        return x11.title();
    }
    window
        .wl_surface()
        .and_then(|s| {
            with_states(&s, |states| {
                states
                    .data_map
                    .get::<XdgToplevelSurfaceData>()
                    .and_then(|d| d.lock().unwrap().title.clone())
            })
        })
        .unwrap_or_default()
}

pub fn window_app_id(window: &Window) -> String {
    use smithay::wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData};
    if let Some(x11) = window.x11_surface() {
        let class = x11.class();
        // Steam marks its own client windows with STEAM_GAME=769 too; they are
        // still Steam, not a game, or nothing finds them to show Steam again.
        if !class.eq_ignore_ascii_case("steam")
            && let Some(id) = crate::state::wstate(window).steam_app_id.get() {
            return format!("steam_app_{id}");
        }
        return class;
    }
    window
        .wl_surface()
        .and_then(|s| {
            with_states(&s, |states| {
                states
                    .data_map
                    .get::<XdgToplevelSurfaceData>()
                    .and_then(|d| d.lock().unwrap().app_id.clone())
            })
        })
        .unwrap_or_default()
}
