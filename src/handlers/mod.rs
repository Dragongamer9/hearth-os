pub(crate) mod x11_metadata;
mod compositor;
mod layer;
pub mod xdg;
mod xwayland;

use std::os::fd::OwnedFd;

use smithay::{
    backend::allocator::dmabuf::Dmabuf,
    input::{
        Seat, SeatHandler, SeatState,
        dnd::{DnDGrab, DndGrabHandler, DndTarget, GrabType, Source},
        keyboard::LedState,
        pointer::{CursorImageStatus, Focus, PointerHandle},
    },
    output::Output,
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{Logical, Point, Serial},
    wayland::{
        compositor::{get_parent, with_states},
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        drm_syncobj::{DrmSyncobjHandler, DrmSyncobjState},
        fractional_scale::{FractionalScaleHandler, with_fractional_scale},
        idle_inhibit::IdleInhibitHandler,
        keyboard_shortcuts_inhibit::{
            KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitor,
        },
        output::OutputHandler,
        pointer_constraints::{PointerConstraintsHandler, with_pointer_constraint},
        seat::WaylandFocus,
        selection::{
            SelectionHandler, SelectionSource, SelectionTarget,
            data_device::{DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus},
            primary_selection::{PrimarySelectionHandler, PrimarySelectionState, set_primary_focus},
            wlr_data_control::{DataControlHandler, DataControlState},
        },
        session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
        xdg_foreign::{XdgForeignHandler, XdgForeignState},
    },
};
use tracing::warn;

use crate::{
    focus::{KeyboardFocusTarget, PointerFocusTarget},
    state::{Lumen, ostate},
};

impl SeatHandler for Lumen {
    type KeyboardFocus = KeyboardFocusTarget;
    type PointerFocus = PointerFocusTarget;
    type TouchFocus = PointerFocusTarget;

    fn seat_state(&mut self) -> &mut SeatState<Lumen> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&KeyboardFocusTarget>) {
        let dh = &self.display_handle;
        let client = focused
            .and_then(WaylandFocus::wl_surface)
            .and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client.clone());
        set_primary_focus(dh, seat, client);
        self.ui.mark_dirty();
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor_status = image;
        self.queue_redraw_all();
    }

    fn led_state_changed(&mut self, _seat: &Seat<Self>, led_state: LedState) {
        self.backend.update_led_state(led_state);
    }
}

impl smithay::input::tablet::TabletSeatHandler for Lumen {
    type ToolFocus = WlSurface;
}

impl SelectionHandler for Lumen {
    type SelectionUserData = ();

    fn new_selection(&mut self, ty: SelectionTarget, source: Option<SelectionSource>, _seat: Seat<Self>) {
        if let Some(xwm) = self.xwm.as_mut()
            && let Err(err) = xwm.new_selection(ty, source.map(|s| s.mime_types()))
        {
            warn!(?err, ?ty, "failed to set Xwayland selection");
        }
    }

    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        _user_data: &(),
    ) {
        if let Some(xwm) = self.xwm.as_mut()
            && let Err(err) = xwm.send_selection(ty, mime_type, fd)
        {
            warn!(?err, "failed to send selection to Xwayland");
        }
    }
}

impl DataDeviceHandler for Lumen {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}

impl WaylandDndGrabHandler for Lumen {
    fn dnd_requested<S: Source>(
        &mut self,
        source: S,
        icon: Option<WlSurface>,
        seat: Seat<Self>,
        serial: Serial,
        type_: GrabType,
    ) {
        self.dnd_icon = icon;
        match type_ {
            GrabType::Pointer => {
                let pointer = seat.get_pointer().unwrap();
                let Some(start) = pointer.grab_start_data() else {
                    source.cancel();
                    return;
                };
                let grab = DnDGrab::new_pointer(&self.display_handle, start, source, seat);
                pointer.set_grab(self, grab, serial, Focus::Keep);
            }
            GrabType::Touch => {
                let Some(touch) = seat.get_touch() else {
                    source.cancel();
                    return;
                };
                let Some(start) = touch.grab_start_data() else {
                    source.cancel();
                    return;
                };
                let grab = DnDGrab::new_touch(&self.display_handle, start, source, seat);
                touch.set_grab(self, grab, serial);
            }
        }
    }
}

impl DndGrabHandler for Lumen {
    fn dropped(
        &mut self,
        _target: Option<DndTarget<'_, Self>>,
        _validated: bool,
        _seat: Seat<Self>,
        _location: Point<f64, Logical>,
    ) {
        self.dnd_icon = None;
        self.queue_redraw_all();
    }
}

impl PrimarySelectionHandler for Lumen {
    fn primary_selection_state(&mut self) -> &mut PrimarySelectionState {
        &mut self.primary_selection_state
    }
}

impl DataControlHandler for Lumen {
    fn data_control_state(&mut self) -> &mut DataControlState {
        &mut self.data_control_state
    }
}

impl OutputHandler for Lumen {}

impl DmabufHandler for Lumen {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    fn dmabuf_imported(&mut self, _global: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        if self.backend.import_dmabuf(&dmabuf) {
            let _ = notifier.successful::<Lumen>();
        } else {
            notifier.failed();
        }
    }
}

impl DrmSyncobjHandler for Lumen {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        self.syncobj_state.as_mut()
    }
}

impl FractionalScaleHandler for Lumen {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let mut root = surface.clone();
        while let Some(parent) = get_parent(&root) {
            root = parent;
        }
        let output = self
            .window_for_surface(&root)
            .and_then(|(_, w)| self.output_for_window(&w))
            .or_else(|| self.outputs.first().cloned());
        if let Some(output) = output {
            with_states(&surface, |states| {
                with_fractional_scale(states, |fs| {
                    fs.set_preferred_scale(output.current_scale().fractional_scale());
                });
            });
        }
    }
}

impl Lumen {
    /// How many client units make one logical pixel for `surface`'s client
    /// (Xwayland runs at the output's scale; everything else at 1).
    pub fn client_scale_of(&self, surface: &WlSurface) -> f64 {
        use smithay::reexports::wayland_server::Resource;
        surface
            .client()
            .map(|client| smithay::wayland::compositor::CompositorHandler::client_compositor_state(self, &client).client_scale())
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0)
    }
}

impl PointerConstraintsHandler for Lumen {
    fn new_constraint(&mut self, surface: &WlSurface, pointer: &PointerHandle<Self>) {
        // Activate immediately if the surface already has pointer focus (games
        // grabbing the mouse on startup).
        if self.constraint_focus_allowed(surface) && pointer
            .current_focus()
            .and_then(|f| f.wl_surface().map(|s| s.into_owned()))
            .as_ref()
            == Some(surface)
        {
            with_pointer_constraint(surface, pointer, |constraint| {
                if let Some(c) = constraint {
                    c.activate();
                }
            });
        }
    }

    fn cursor_position_hint(
        &mut self,
        surface: &WlSurface,
        pointer: &PointerHandle<Self>,
        location: Point<f64, Logical>,
    ) {
        let active = with_pointer_constraint(surface, pointer, |c| c.is_some_and(|c| c.is_active()));
        if !active {
            return;
        }
        let mut root = surface.clone();
        while let Some(parent) = get_parent(&root) {
            root = parent;
        }
        if let Some((ws, window)) = self.window_for_surface(&root)
            && let Some(loc) = self.workspaces[ws].element_location(&window)
        {
            let origin = loc - window.geometry().loc;
            // The hint is in the client's units (2x for scaled X11 games).
            let scale = self.client_scale_of(surface);
            pointer.set_location(origin.to_f64() + location.downscale(scale));
        }
    }
}

impl KeyboardShortcutsInhibitHandler for Lumen {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.keyboard_shortcuts_inhibit_state
    }

    fn new_inhibitor(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        // Remote desktop / VM viewers ask for this; the emergency exit
        // (Ctrl+Alt+Backspace), VT switching and reserved Alt+Tab still work.
        inhibitor.activate();
    }
}

impl XdgForeignHandler for Lumen {
    fn xdg_foreign_state(&mut self) -> &mut XdgForeignState {
        &mut self.xdg_foreign_state
    }
}

impl IdleInhibitHandler for Lumen {
    fn inhibit(&mut self, surface: WlSurface) {
        self.idle_inhibitors.push(surface);
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        self.idle_inhibitors.retain(|s| s != &surface);
    }
}

impl SessionLockHandler for Lumen {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.session_lock_state
    }

    fn lock(&mut self, confirmation: SessionLocker) {
        self.locked = true;
        self.ui.close_all();
        self.super_tap = false;
        let keyboard = self.keyboard.clone();
        // A live Xwayland grab ignores set_focus, including lockscreen focus.
        keyboard.unset_grab(self);
        keyboard.set_focus(self, None, smithay::utils::SERIAL_COUNTER.next_serial());
        confirmation.lock();
        self.queue_redraw_all();
    }

    fn unlock(&mut self) {
        self.locked = false;
        for output in &self.outputs {
            ostate(output).lock_surface.replace(None);
        }
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, None, smithay::utils::SERIAL_COUNTER.next_serial());
        if let Some(window) = self.space().elements().last().cloned() {
            self.focus_window(Some(&window));
        }
        self.queue_redraw_all();
    }

    fn new_surface(&mut self, surface: LockSurface, wl_output: smithay::reexports::wayland_server::protocol::wl_output::WlOutput) {
        let Some(output) = Output::from_resource(&wl_output) else {
            return;
        };
        if let Some(geo) = self.output_geometry(&output) {
            surface.with_pending_state(|s| {
                s.size = Some((geo.size.w as u32, geo.size.h as u32).into());
            });
            surface.send_configure();
        }
        let wl = surface.wl_surface().clone();
        ostate(&output).lock_surface.replace(Some(surface));
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, Some(KeyboardFocusTarget::Lock(wl)), smithay::utils::SERIAL_COUNTER.next_serial());
        self.queue_redraw(&output);
    }
}
