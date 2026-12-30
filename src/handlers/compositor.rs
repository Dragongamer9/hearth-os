use smithay::{
    backend::renderer::utils::{on_commit_buffer_handler, with_renderer_surface_state},
    desktop::{PopupKind, WindowSurfaceType, layer_map_for_output},
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::{
        calloop::Interest,
        wayland_server::{
            Client, Resource,
            protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface},
        },
    },
    wayland::{
        buffer::BufferHandler,
        compositor::{
            BufferAssignment, CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes,
            add_blocker, add_pre_commit_hook, get_parent, is_sync_subsurface, with_states,
        },
        dmabuf::get_dmabuf,
        seat::WaylandFocus,
        drm_syncobj::DrmSyncobjCachedState,
        shell::{wlr_layer::LayerSurfaceData, xdg::XdgToplevelSurfaceData},
        shm::{ShmHandler, ShmState},
    },
    xwayland::XWaylandClientData,
};

use crate::state::{ClientState, Lumen};

impl BufferHandler for Lumen {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

impl ShmHandler for Lumen {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl CompositorHandler for Lumen {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        if let Some(state) = client.get_data::<XWaylandClientData>() {
            return &state.compositor_state;
        }
        &client
            .get_data::<ClientState>()
            .expect("unknown client data type")
            .compositor_state
    }

    fn new_surface(&mut self, surface: &WlSurface) {
        // Hold back commits until the client's GPU work (implicit dmabuf fence or
        // explicit syncobj acquire point) has finished, so we never sample a
        // half-rendered buffer.
        add_pre_commit_hook::<Self, _>(surface, |state, _dh, surface| {
            let mut acquire_point = None;
            let dmabuf = with_states(surface, |data| {
                acquire_point.clone_from(
                    &data
                        .cached_state
                        .get::<DrmSyncobjCachedState>()
                        .pending()
                        .acquire_point,
                );
                data.cached_state
                    .get::<SurfaceAttributes>()
                    .pending()
                    .buffer
                    .as_ref()
                    .and_then(|assignment| match assignment {
                        BufferAssignment::NewBuffer(buffer) => get_dmabuf(buffer).cloned().ok(),
                        _ => None,
                    })
            });
            let Some(dmabuf) = dmabuf else {
                return;
            };
            let Some(client) = surface.client() else {
                return;
            };
            if let Some(acquire_point) = acquire_point
                && let Ok((blocker, source)) = acquire_point.generate_blocker()
            {
                let client = client.clone();
                let res = state.loop_handle.insert_source(source, move |_, _, state| {
                    let dh = state.display_handle.clone();
                    state.client_compositor_state(&client).blocker_cleared(state, &dh);
                    Ok(())
                });
                if res.is_ok() {
                    add_blocker(surface, blocker);
                    return;
                }
            }
            if let Ok((blocker, source)) = dmabuf.generate_blocker(Interest::READ) {
                let res = state.loop_handle.insert_source(source, move |_, _, state| {
                    let dh = state.display_handle.clone();
                    state.client_compositor_state(&client).blocker_cleared(state, &dh);
                    Ok(())
                });
                if res.is_ok() {
                    add_blocker(surface, blocker);
                }
            }
        });
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.backend.early_import(surface);

        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some((ws, window)) = self.window_for_surface(&root) {
                window.on_commit();
                if &root == surface {
                    let has_buffer = with_renderer_surface_state(surface, |s| s.buffer().is_some())
                        .unwrap_or(false);
                    if !has_buffer && window.toplevel().is_some() {
                        // A null buffer unmaps the toplevel; it may map again later.
                        self.unmap_window(ws, &window);
                    } else {
                        self.handle_buffer_offset(ws, &window, surface);
                        self.resize_commit_fixup(&window);
                    }
                }
            } else if let Some(idx) = self.unmapped.iter().position(|w| w.wl_surface().is_some_and(|s| *s == root)) {
                let window = self.unmapped[idx].clone();
                window.on_commit();
                if &root == surface {
                    let initial_sent = with_states(surface, |states| {
                        states
                            .data_map
                            .get::<XdgToplevelSurfaceData>()
                            .is_some_and(|d| d.lock().unwrap().initial_configure_sent)
                    });
                    let has_buffer =
                        with_renderer_surface_state(surface, |s| s.buffer().is_some()).unwrap_or(false);
                    if !initial_sent {
                        self.prepare_initial_configure(&window);
                        if let Some(toplevel) = window.toplevel() {
                            toplevel.send_configure();
                        }
                    } else if has_buffer {
                        self.unmapped.remove(idx);
                        self.map_new_window(window);
                    }
                }
            }
        }

        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
        {
            // The initial configure is always allowed.
            let _ = popup.send_configure();
        }

        self.commit_layer_surface(surface);

        if matches!(&self.cursor_status, CursorImageStatus::Surface(s) if s == surface) {
            with_states(surface, |states| {
                if let Some(attrs) = states.data_map.get::<CursorImageSurfaceData>() {
                    let delta = states
                        .cached_state
                        .get::<SurfaceAttributes>()
                        .current()
                        .buffer_delta
                        .take();
                    if let Some(delta) = delta {
                        attrs.lock().unwrap().hotspot -= delta;
                    }
                }
            });
        }

        // With VRR, a fullscreen game's own frames set the refresh rate.
        self.vrr_game_commit = self.is_fullscreen_surface(surface);
        self.queue_redraw_for_surface(surface);
        self.vrr_game_commit = false;
    }
}

impl Lumen {
    /// Whether `surface` belongs to a fullscreen window.
    fn is_fullscreen_surface(&self, surface: &WlSurface) -> bool {
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        self.window_for_surface(&root)
            .is_some_and(|(_, w)| crate::state::wstate(&w).mode.get() == crate::state::WindowMode::Fullscreen)
    }

    fn handle_buffer_offset(&mut self, ws: usize, window: &smithay::desktop::Window, surface: &WlSurface) {
        let delta = with_states(surface, |states| {
            states
                .cached_state
                .get::<SurfaceAttributes>()
                .current()
                .buffer_delta
                .take()
        });
        if let Some(delta) = delta
            && delta != (0, 0).into()
            && let Some(loc) = self.workspaces[ws].element_location(window)
        {
            self.workspaces[ws].map_element(window.clone(), loc + delta, false);
        }
    }

    fn commit_layer_surface(&mut self, surface: &WlSurface) {
        let Some(output) = self
            .outputs
            .iter()
            .find(|o| {
                layer_map_for_output(o)
                    .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                    .is_some()
            })
            .cloned()
        else {
            return;
        };
        let initial_sent = with_states(surface, |states| {
            states
                .data_map
                .get::<LayerSurfaceData>()
                .is_some_and(|d| d.lock().unwrap().initial_configure_sent)
        });
        let mut map = layer_map_for_output(&output);
        map.arrange();
        if !initial_sent && let Some(layer) = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL) {
            layer.layer_surface().send_configure();
        }
        drop(map);
        // Exclusive zones may have changed; keep maximized windows fitting.
        self.relayout_output(&output);
    }
}
