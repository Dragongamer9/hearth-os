//! Window management: placement, focus, modes and workspaces.

pub mod grabs;

use smithay::xwayland::xwm::WmWindowType;
use std::time::Instant;

use smithay::{
    desktop::{Window, layer_map_for_output},
    output::Output,
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Size},
    wayland::compositor::with_states,
};

use crate::{
    focus::KeyboardFocusTarget,
    state::{Lumen, WindowMode, wstate},
};

/// Height of the server-side title bar, in logical pixels.
pub const TITLEBAR: i32 = 38;

/// Width of a window's server-side title bar. A maximized window's bar always
/// reaches the work area's right edge, even when the client picked a slightly
/// narrower size (e.g. terminals snapping to character cells), so flinging the
/// pointer into the top-right corner always lands on Close.
pub fn titlebar_width(window: &Window, frame: Rectangle<i32, Logical>, area: Rectangle<i32, Logical>) -> i32 {
    if wstate(window).mode.get() == WindowMode::Maximized {
        frame.size.w.max(area.loc.x + area.size.w - frame.loc.x)
    } else {
        frame.size.w
    }
}

impl Lumen {
    /// The title bar band of `window` (global logical), or `None` without one.
    pub fn titlebar_rect(&self, window: &Window) -> Option<Rectangle<i32, Logical>> {
        if titlebar_height(window) == 0 {
            return None;
        }
        let frame = self.frame_rect(window)?;
        let area = self.output_for_window(window).map(|o| self.work_area(&o)).unwrap_or(frame);
        Some(Rectangle::new(frame.loc, (titlebar_width(window, frame, area), TITLEBAR).into()))
    }

    /// The window's frame: its geometry plus the title bar when server-side decorated.
    pub fn frame_rect(&self, window: &Window) -> Option<Rectangle<i32, Logical>> {
        let ws = self.workspace_of(window)?;
        let loc = self.workspaces[ws].element_location(window)?;
        let size = window.geometry().size;
        Some(frame_from_client(window, Rectangle::new(loc, size)))
    }

    fn place_frame(&mut self, window: &Window, frame_loc: Point<i32, Logical>) {
        let Some(ws) = self.workspace_of(window) else {
            return;
        };
        let loc = frame_loc + Point::from((0, titlebar_height(window)));
        self.workspaces[ws].map_element(window.clone(), loc, false);
        self.configure_x11_position(window, loc);
    }

    /// Move the visible client geometry without resizing its buffer or shadows.
    pub(crate) fn configure_x11_position(&self, window: &Window, loc: Point<i32, Logical>) {
        if let Some(x11) = window.x11_surface() {
            let mut rect = x11.last_configure();
            let extents = x11.frame_extents();
            rect.loc = loc - Point::from((extents.left, extents.top));
            let _ = x11.configure(rect);
        }
    }

    /// Asks the client to take the given frame size (`None` lets it choose).
    fn configure_frame_size(&mut self, window: &Window, frame_size: Option<Size<i32, Logical>>, mode: WindowMode) {
        let client_size = frame_size.map(|s| {
            let t = if mode == WindowMode::Fullscreen { 0 } else { titlebar_height(window) };
            Size::from((s.w.max(1), (s.h - t).max(1)))
        });
        if let Some(toplevel) = window.toplevel() {
            wstate(window).resize_requested.set(client_size.map(|size| (size, Instant::now())));
            toplevel.with_pending_state(|state| {
                state.size = client_size;
                for s in [
                    xdg_toplevel::State::Maximized,
                    xdg_toplevel::State::Fullscreen,
                    xdg_toplevel::State::TiledLeft,
                    xdg_toplevel::State::TiledRight,
                    xdg_toplevel::State::TiledTop,
                    xdg_toplevel::State::TiledBottom,
                ] {
                    state.states.unset(s);
                }
                match mode {
                    WindowMode::Maximized => {
                        state.states.set(xdg_toplevel::State::Maximized);
                    }
                    WindowMode::Fullscreen => {
                        state.states.set(xdg_toplevel::State::Fullscreen);
                    }
                    WindowMode::TiledLeft | WindowMode::TiledRight => {
                        state.states.set(if mode == WindowMode::TiledLeft {
                            xdg_toplevel::State::TiledLeft
                        } else {
                            xdg_toplevel::State::TiledRight
                        });
                        state.states.set(xdg_toplevel::State::TiledTop);
                        state.states.set(xdg_toplevel::State::TiledBottom);
                    }
                    WindowMode::Floating => {}
                }
            });
            if toplevel.is_initial_configure_sent() {
                toplevel.send_pending_configure();
            }
        } else if let Some(x11) = window.x11_surface() {
            let _ = x11.set_maximized(mode == WindowMode::Maximized);
            let _ = x11.set_fullscreen(mode == WindowMode::Fullscreen);
            if let (Some(size), Some(ws)) = (client_size, self.workspace_of(window))
                && let Some(loc) = self.workspaces[ws].element_location(window)
            {
                let _ = x11.configure(Rectangle::new(loc, size) + x11.frame_extents());
            }
        }
    }

    /// Sets bounds and decoration-dependent sizing before the first configure.
    pub fn prepare_initial_configure(&mut self, window: &Window) {
        let output = self.output_under(self.pointer.current_location());
        let Some(output) = output else {
            return;
        };
        let area = self.work_area(&output);
        let mode = wstate(window).mode.get();
        let Some(toplevel) = window.toplevel() else {
            return;
        };
        let wants_max = toplevel.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Maximized));
        toplevel.with_pending_state(|state| {
            state.bounds = Some((area.size.w, area.size.h - titlebar_height(window)).into());
        });
        if mode == WindowMode::Fullscreen {
            let geo = self.output_geometry(&output).unwrap_or(area);
            toplevel.with_pending_state(|state| state.size = Some(geo.size));
        } else if wants_max {
            wstate(window).mode.set(WindowMode::Maximized);
            toplevel.with_pending_state(|state| {
                state.size = Some((area.size.w, area.size.h - titlebar_height(window)).into());
            });
        }
    }

    /// Places a window that just got its first buffer, maps and focuses it.
    pub fn map_new_window(&mut self, window: Window) {
        let pointer = self.pointer.current_location();
        let Some(output) = self.parent_output(&window).or_else(|| self.output_under(pointer)) else {
            return;
        };
        let area = self.work_area(&output);
        let st = wstate(&window);
        let mode = st.mode.get();

        // Map first so geometry queries work, then position.
        let ws = self.active_ws;
        self.workspaces[ws].map_element(window.clone(), area.loc, false);

        match mode {
            WindowMode::Fullscreen | WindowMode::Maximized => {
                st.mode.set(WindowMode::Floating);
                self.center_window(&window, &output);
                self.set_window_mode(&window, mode);
            }
            _ => {
                let mut size = frame_from_client(&window, Rectangle::from_size(window.geometry().size)).size;
                if size.w > area.size.w || size.h > area.size.h {
                    size = Size::from((
                        size.w.min(area.size.w * 9 / 10),
                        size.h.min(area.size.h * 9 / 10),
                    ));
                    self.configure_frame_size(&window, Some(size), WindowMode::Floating);
                }
                if let Some(parent_rect) = self.parent_frame(&window) {
                    let loc = parent_rect.loc + Point::from(((parent_rect.size.w - size.w) / 2, (parent_rect.size.h - size.h) / 2));
                    self.place_frame(&window, loc);
                } else {
                    let mut loc = area.loc + Point::from(((area.size.w - size.w) / 2, (area.size.h - size.h) / 2));
                    // Cascade so stacked windows don't hide each other exactly.
                    while self
                        .space()
                        .elements()
                        .filter(|w| *w != &window)
                        .any(|w| self.frame_rect(w).is_some_and(|r| r.loc == loc))
                    {
                        loc += (32, 32).into();
                    }
                    self.place_frame(&window, loc);
                }
            }
        }
        st.placed.set(true);
        self.single_launches.remove(&crate::handlers::xdg::window_app_id(&window));
        // Nothing was on screen before this, so a window opening maximized has no
        // old frame to transition from: drop that ghost and just fade in, once
        // the client has drawn at its new size.
        self.ghosts.retain(|g| g.window_id != window.id());
        self.fade_in_window(&window, matches!(mode, WindowMode::Fullscreen | WindowMode::Maximized));
        tracing::info!(
            title = crate::handlers::xdg::window_title(&window),
            frame = ?self.frame_rect(&window),
            geometry = ?window.geometry(),
            ssd = st.ssd.get(),
            "window mapped"
        );
        self.focus_window(Some(&window));
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    fn parent_output(&self, window: &Window) -> Option<Output> {
        let parent = window.toplevel()?.parent()?;
        let (_, pw) = self.window_for_surface(&parent)?;
        self.output_for_window(&pw)
    }

    fn parent_frame(&self, window: &Window) -> Option<Rectangle<i32, Logical>> {
        let parent = window.toplevel()?.parent()?;
        let (_, pw) = self.window_for_surface(&parent)?;
        self.frame_rect(&pw)
    }

    pub fn center_window(&mut self, window: &Window, output: &Output) {
        let area = self.work_area(output);
        let size = self.frame_rect(window).map(|r| r.size).unwrap_or_default();
        let loc = area.loc + Point::from(((area.size.w - size.w).max(0) / 2, (area.size.h - size.h).max(0) / 2));
        self.place_frame(window, loc);
    }

    pub fn set_window_mode(&mut self, window: &Window, mode: WindowMode) {
        let Some(output) = self.output_for_window(window) else { return };
        self.set_window_mode_on_output(window, mode, &output);
    }

    pub(crate) fn set_window_mode_on_output(&mut self, window: &Window, mode: WindowMode, output: &Output) {
        self.cancel_x11_resize(window);
        let st = wstate(window);
        let old = st.mode.get();
        let before = self.frame_rect(window);
        let previous_anim = st.anim.get();
        let transition = old != mode && mode != WindowMode::Fullscreen && old != WindowMode::Fullscreen && crate::ui::animations();
        let waiting = transition && previous_anim.is_some_and(|a| a.stationary && a.start.is_none());
        let held = waiting.then(|| self.ghosts.iter().position(|g| g.window_id == window.id()
            && g.kind == crate::anim::GhostKind::Reconfigure)).flatten().map(|i| self.ghosts.remove(i));
        let shown = held.as_ref().map(|g| g.from)
            .or_else(|| before.map(|r| previous_anim.map(|a| a.shown(r.to_f64())).unwrap_or(r.to_f64())));
        if transition {
            self.ghosts.retain(|g| g.window_id != window.id());
            if let Some(mut ghost) = held {
                ghost.start = Instant::now();
                self.ghosts.push(ghost);
            } else {
                self.push_ghost(window, crate::anim::GhostKind::Close, crate::anim::MAXIMIZE);
            }
            if let Some(ghost) = self.ghosts.last_mut().filter(|g| g.window_id == window.id()) {
                ghost.kind = crate::anim::GhostKind::Reconfigure;
                ghost.follow = Some(window.clone());
                if let Some(shown) = shown { ghost.from = shown; }
            }
        }
        if old == WindowMode::Floating && mode != WindowMode::Floating {
            // A rapid reversal may precede the restore buffer. Save the
            // requested floating destination, not that still-maximized buffer.
            st.restore.set(previous_anim.and_then(|a| a.to).map(|r| r.to_i32_round()).or(before));
        }
        let area = self.work_area(&output);
        let full = self.output_geometry(&output).unwrap_or(area);
        let animation_target = match mode {
            WindowMode::Floating => st.restore.get().or(before),
            WindowMode::Maximized => Some(area),
            WindowMode::TiledLeft | WindowMode::TiledRight => Some(self.tile_target(window, mode, output)),
            WindowMode::Fullscreen => Some(full),
        };
        st.mode.set(mode);
        if let Some(x11) = window.x11_surface() {
            // X11 window managers commit the frame position and size as one
            // configure operation. Steam can issue its own ConfigureNotify
            // while it is being snapped; separate resize-then-move requests
            // leave a race where it ends up at (0, 0).
            let target = match mode {
                WindowMode::Floating => st.restore.take().or(before).unwrap_or_else(|| {
                    let size = frame_from_client(window, Rectangle::from_size(x11.geometry().size)).size;
                    let loc = area.loc + Point::from(((area.size.w - size.w).max(0) / 2, (area.size.h - size.h).max(0) / 2));
                    Rectangle::new(loc, size)
                }),
                WindowMode::Maximized => area,
                WindowMode::TiledLeft | WindowMode::TiledRight => self.tile_target(window, mode, output),
                WindowMode::Fullscreen => full,
            };
            let titlebar = titlebar_height(window);
            let client = Rectangle::new(
                target.loc + Point::from((0, titlebar)),
                (target.size.w.max(1), (target.size.h - titlebar).max(1)).into(),
            );
            let _ = x11.set_maximized(mode == WindowMode::Maximized);
            let _ = x11.set_fullscreen(mode == WindowMode::Fullscreen);
            let _ = x11.configure(client + x11.frame_extents());
            if let Some(ws) = self.workspace_of(window) {
                self.workspaces[ws].map_element(window.clone(), client.loc, false);
            }
            if mode == WindowMode::Fullscreen {
                self.focus_window(Some(window));
            }
        } else {
            match mode {
                WindowMode::Floating => {
                    let restore = st.restore.take();
                    let size = restore.map(|r| r.size);
                    self.configure_frame_size(window, size, mode);
                    match restore {
                        Some(r) => self.place_frame(window, r.loc),
                        None => self.center_window(window, &output),
                    }
                }
                WindowMode::Maximized => {
                    self.configure_frame_size(window, Some(area.size), mode);
                    self.place_frame(window, area.loc);
                }
                WindowMode::TiledLeft | WindowMode::TiledRight => {
                    let target = self.tile_target(window, mode, output);
                    self.configure_frame_size(window, Some(target.size), mode);
                    self.place_frame(window, target.loc);
                }
                WindowMode::Fullscreen => {
                    self.configure_frame_size(window, Some(full.size), mode);
                    if let Some(ws) = self.workspace_of(window) {
                        self.workspaces[ws].map_element(window.clone(), full.loc, false);
                    }
                    self.focus_window(Some(window));
                }
            }
        }
        if let Some(shown) = shown
            && old != mode
            && mode != WindowMode::Fullscreen
            && old != WindowMode::Fullscreen
        {
            let wait = animation_target.is_some_and(|target| crate::anim::needs_resize(
                target, window.geometry().size, titlebar_height(window)));
            self.animate_from(window, shown, crate::anim::MAXIMIZE, crate::ui::Curve::STANDARD, wait);
            if let Some(mut anim) = st.anim.get() {
                anim.stationary = true;
                anim.to = animation_target.map(|r| r.to_f64());
                st.anim.set(Some(anim));
            }
        } else if old != mode || !crate::ui::animations() {
            st.anim.set(None);
        }
        let tiled = |m| matches!(m, WindowMode::TiledLeft | WindowMode::TiledRight);
        if old != mode
            && (tiled(old) || tiled(mode))
            && let Some(ws) = self.workspace_of(window)
        {
            self.retile(ws, output, Some(window));
        }
        self.queue_redraw_all();
    }

    /// The frame `window` gets when tiled as `mode`, making room for the
    /// minimum widths of the windows tiled on that output.
    pub(crate) fn tile_target(&self, window: &Window, mode: WindowMode, output: &Output) -> Rectangle<i32, Logical> {
        let (mut left, mut right) = (0, 0);
        if let Some(ws) = self.workspace_of(window) {
            for other in self.workspaces[ws].elements().filter(|w| *w != window && is_managed(w)) {
                if self.output_for_window(other).as_ref() != Some(output) {
                    continue;
                }
                match wstate(other).mode.get() {
                    WindowMode::TiledLeft => left = left.max(size_constraints(other).0.w),
                    WindowMode::TiledRight => right = right.max(size_constraints(other).0.w),
                    _ => {}
                }
            }
        }
        let own = size_constraints(window).0.w;
        if mode == WindowMode::TiledRight { right = right.max(own) } else { left = left.max(own) }
        tile_rect_fitted(self.work_area(output), mode == WindowMode::TiledRight, left, right)
    }

    /// Moves the windows tiled on `output` to where the current split puts them.
    fn retile(&mut self, ws: usize, output: &Output, except: Option<&Window>) {
        let windows: Vec<Window> = self.workspaces[ws]
            .elements()
            .filter(|w| Some(*w) != except && is_managed(w) && self.output_for_window(w).as_ref() == Some(output))
            .cloned()
            .collect();
        for window in windows {
            let mode = wstate(&window).mode.get();
            if matches!(mode, WindowMode::TiledLeft | WindowMode::TiledRight)
                && self.frame_rect(&window) != Some(self.tile_target(&window, mode, output))
            {
                self.set_window_mode_on_output(&window, mode, output);
            }
        }
    }

    pub fn toggle_mode(&mut self, window: &Window, mode: WindowMode) {
        let next = if wstate(window).mode.get() == mode {
            WindowMode::Floating
        } else {
            mode
        };
        self.set_window_mode(window, next);
    }

    /// Re-applies output-relative geometry, e.g. after the exclusive zone changed.
    pub fn relayout_output(&mut self, output: &Output) {
        // LayerMap caches its non-exclusive zone. Refresh it before querying
        // work_area: a scale/mode change otherwise leaves snap targets and
        // maximized windows sized for the previous logical output.
        layer_map_for_output(output).arrange();
        let windows: Vec<Window> = self
            .workspaces
            .iter()
            .flat_map(|s| s.elements().cloned().collect::<Vec<_>>())
            .filter(|window| self.output_for_window(window).as_ref() == Some(output))
            .collect();
        self.relayout_windows(output, windows);
        self.recover_pointer();
    }

    pub(crate) fn relayout_windows(&mut self, output: &Output, windows: Vec<Window>) {
        let area = self.work_area(output);
        for window in windows {
            if !is_managed(&window) {
                continue;
            }
            let st = wstate(&window);
            if let Some(anchor) = window.user_data().get::<grabs::ResizeAnchor>() {
                anchor.clear();
            }
            self.cancel_x11_resize(&window);
            let mode = st.mode.get();
            let saved = st.restore.get().map(|r| fit_frame(r, area));
            if let Some(toplevel) = window.toplevel() {
                toplevel.with_pending_state(|state| {
                    state.bounds = Some((area.size.w, (area.size.h - titlebar_height(&window)).max(1)).into());
                });
            }
            if mode != WindowMode::Floating {
                // Re-apply without overwriting the saved floating geometry.
                st.mode.set(WindowMode::Floating);
                self.set_window_mode_on_output(&window, mode, output);
            } else if let Some(frame) = self.frame_rect(&window) {
                let target = fit_frame(frame, area);
                if target != frame {
                    self.cancel_x11_resize(&window);
                    self.configure_frame_size(&window, Some(target.size), mode);
                    self.place_frame(&window, target.loc);
                } else if let Some(toplevel) = window.toplevel() {
                    toplevel.send_pending_configure();
                }
            }
            st.restore.set(saved);
            // Old animation destinations belong to the previous work area.
            st.anim.set(None);
        }
        self.ui.set_snap_preview(None);
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    pub fn move_window_to_output(&mut self, window: &Window, output: &Output) {
        if self.output_for_window(window).as_ref() != Some(output) {
            self.center_window(window, output);
        }
    }

    pub fn focus_window(&mut self, window: Option<&Window>) {
        let serial = SERIAL_COUNTER.next_serial();
        if self.locked {
            return;
        }
        if self.focused_window().as_ref() != window {
            self.release_window_input(serial);
        }
        match window {
            Some(window) => {
                if let Some(ws) = self.workspace_of(window) {
                    self.workspaces[ws].raise_element(window, true);
                }
                if let Some(x11) = window.x11_surface()
                    && let Some(xwm) = self.xwm.as_mut()
                {
                    let _ = xwm.raise_window(x11);
                }
                for w in self.workspaces.iter().flat_map(|s| s.elements()) {
                    if let Some(t) = w.toplevel() {
                        t.send_pending_configure();
                    }
                }
                let keyboard = self.keyboard.clone();
                keyboard.set_focus(self, Some(KeyboardFocusTarget::Window(window.clone())), serial);
            }
            None => {
                for w in self.workspaces.iter().flat_map(|s| s.elements()) {
                    w.set_activated(false);
                    if let Some(t) = w.toplevel() {
                        t.send_pending_configure();
                    }
                }
                let keyboard = self.keyboard.clone();
                keyboard.set_focus(self, None, serial);
            }
        }
        self.refresh_pointer_focus();
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    /// Release game capture before an explicit window focus change. Only the
    /// Xwayland keyboard grab overrides focus requests; leave other grab types
    /// (e.g. popup grabs) to their existing protocol lifecycle.
    fn release_window_input(&mut self, serial: smithay::utils::Serial) {
        use smithay::wayland::{seat::WaylandFocus, pointer_constraints::with_pointer_constraint,
            xwayland_keyboard_grab::XWaylandKeyboardGrab};
        let keyboard = self.keyboard.clone();
        if keyboard.with_grab(|_, g| g.is::<XWaylandKeyboardGrab<Lumen>>()).unwrap_or(false) {
            keyboard.unset_grab(self);
        }
        let pointer = self.pointer.clone();
        if let Some(surface) = pointer.current_focus().and_then(|f| f.wl_surface().map(|s| s.into_owned())) {
            with_pointer_constraint(&surface, &pointer, |c| {
                if let Some(c) = c { c.deactivate(); }
            });
        }
        if pointer.is_grabbed() {
            pointer.unset_grab(self, serial, smithay::backend::input::InputTime::now());
        }
    }

    /// A game behind the focused window must not recapture a stationary mouse.
    pub(crate) fn constraint_focus_allowed(&self, surface: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface) -> bool {
        if self.locked || self.auth.is_some() || self.greeter.is_some() || self.screenshot_active() {
            return false;
        }
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) { root = parent; }
        self.window_for_surface(&root).is_some_and(|(_, w)| self.focused_window().as_ref() == Some(&w))
    }

    /// Focuses the topmost remaining window after the focused one went away.
    pub fn after_window_removed(&mut self, window: &Window) {
        let was_focused = self.focused_window().as_ref() == Some(window) || self.keyboard.current_focus().is_none();
        if was_focused {
            let next = self
                .space()
                .elements()
                .rev()
                .find(|w| w.is_wayland() || w.x11_surface().is_some_and(|x| !is_x11_popup(x)))
                .cloned();
            self.focus_window(next.as_ref());
        }
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    pub fn unmap_window(&mut self, ws: usize, window: &Window) {
        if is_managed(window) {
            self.push_ghost(window, crate::anim::GhostKind::Close, crate::anim::CLOSE);
        }
        let output = self.output_for_window(window);
        self.workspaces[ws].unmap_elem(window);
        // A tile that was squeezed for this window gets its half back.
        if let Some(output) = output {
            self.retile(ws, &output, None);
        }
        if window.toplevel().is_some_and(|t| t.alive()) {
            let st = wstate(window);
            st.placed.set(false);
            self.unmapped.push(window.clone());
        }
        self.after_window_removed(window);
    }

    pub fn close_window(&mut self, window: &Window) {
        // Capture it now: by the time the client unmaps, its buffer is gone.
        if let Some((tex, rect)) = self.snapshot_window(window) {
            self.pending_close.retain(|(id, ..)| *id != window.id());
            self.pending_close.push((window.id(), tex, rect, Instant::now()));
        }
        if let Some(toplevel) = window.toplevel() {
            toplevel.send_close();
        } else if let Some(x11) = window.x11_surface() {
            let _ = x11.close();
        }
    }

    pub fn minimize_window(&mut self, window: &Window) {
        let Some(ws) = self.workspace_of(window) else {
            return;
        };
        wstate(window).minimized_loc.set(self.workspaces[ws].element_location(window));
        self.pending_close.retain(|(id, ..)| *id != window.id());
        // Minimizing mid-restore starts from where the window is drawn now.
        let shown = wstate(window)
            .anim
            .take()
            .zip(self.frame_rect(window))
            .map(|(a, frame)| a.shown(frame.to_f64()));
        self.ghosts.retain(|g| g.window_id != window.id());
        self.push_ghost(window, crate::anim::GhostKind::Minimize, crate::anim::MINIMIZE);
        if let Some(shown) = shown
            && let Some(ghost) = self.ghosts.last_mut().filter(|g| g.window_id == window.id())
        {
            ghost.from = shown;
        }
        self.workspaces[ws].unmap_elem(window);
        // Tell X11 apps they're minimized, or they think they're still on screen
        // and ignore requests to show themselves (Steam's tray menu).
        if let Some(surface) = window.x11_surface() {
            let _ = surface.set_hidden(true);
        }
        self.minimized.push((ws, window.clone()));
        self.after_window_removed(window);
    }

    pub fn unminimize_window(&mut self, window: &Window) {
        let Some(idx) = self.minimized.iter().position(|(_, w)| w == window) else {
            return;
        };
        let (_, window) = self.minimized.remove(idx);
        if let Some(surface) = window.x11_surface() {
            let _ = surface.set_hidden(false);
        }
        let loc = wstate(&window).minimized_loc.take();
        let ws = self.active_ws;
        let fallback = self.outputs.first().and_then(|o| self.output_geometry(o)).map(|g| g.loc).unwrap_or_default();
        self.workspaces[ws].map_element(window.clone(), loc.unwrap_or(fallback), false);
        self.focus_window(Some(&window));
        // A minimize still in progress simply cross-fades with this.
        self.fade_in_window(&window, false);
    }

    /// Brings `window` to the user wherever it is: unminimizes, switches workspace, focuses.
    pub fn activate_window(&mut self, window: &Window) {
        if self.locked { return; }
        if self.minimized.iter().any(|(_, w)| w == window) {
            self.unminimize_window(window);
            return;
        }
        if let Some(ws) = self.workspace_of(window)
            && ws != self.active_ws
        {
            self.switch_workspace(ws);
        }
        self.focus_window(Some(window));
    }

    pub fn switch_workspace(&mut self, ws: usize) {
        if ws >= self.workspaces.len() || ws == self.active_ws {
            return;
        }
        let previous = self.active_ws;
        self.active_ws = ws;
        self.ui.workspace_changed(previous, ws);
        let top = self.space().elements().last().cloned();
        self.focus_window(top.as_ref());
        self.queue_redraw_all();
    }

    pub fn move_window_to_workspace(&mut self, window: &Window, ws: usize) {
        let Some(from) = self.workspace_of(window) else {
            return;
        };
        if ws >= self.workspaces.len() || from == ws {
            return;
        }
        let loc = self.workspaces[from].element_location(window).unwrap_or_default();
        self.workspaces[from].unmap_elem(window);
        self.workspaces[ws].map_element(window.clone(), loc, false);
        self.after_window_removed(window);
    }

    /// All managed (non override-redirect) windows, most recently focused first.
    pub fn window_list(&self) -> Vec<Window> {
        let mut list: Vec<Window> = self
            .space()
            .elements()
            .rev()
            .filter(|w| is_managed(w))
            .cloned()
            .collect();
        for (i, space) in self.workspaces.iter().enumerate() {
            if i != self.active_ws {
                list.extend(space.elements().rev().filter(|w| is_managed(w)).cloned());
            }
        }
        list.extend(self.minimized.iter().map(|(_, w)| w.clone()));
        list
    }
}

pub fn is_managed(window: &Window) -> bool {
    window.is_wayland() || window.x11_surface().is_some_and(|x| !is_x11_popup(x))
}

/// Windows of these types are part of another window, so they aren't placed,
/// focused or decorated. Taking focus can make an app close its own menu.
fn is_popup_type(window_type: Option<WmWindowType>) -> bool {
    matches!(window_type, Some(
        WmWindowType::DropdownMenu | WmWindowType::PopupMenu | WmWindowType::Menu | WmWindowType::Combo
        | WmWindowType::Tooltip | WmWindowType::Notification
    ))
}

/// X11 menus and tooltips that position themselves, with or without override-redirect.
pub fn is_x11_popup(surface: &smithay::xwayland::X11Surface) -> bool {
    surface.is_override_redirect() || is_popup_type(surface.window_type())
}

#[cfg(test)]
mod popup_tests {
    use super::{WmWindowType, is_popup_type};

    #[test]
    fn menus_are_popups_and_app_windows_are_not() {
        for kind in [WmWindowType::DropdownMenu, WmWindowType::PopupMenu, WmWindowType::Menu, WmWindowType::Combo, WmWindowType::Tooltip] {
            assert!(is_popup_type(Some(kind)));
        }
        for kind in [Some(WmWindowType::Normal), Some(WmWindowType::Dialog), Some(WmWindowType::Utility), None] {
            assert!(!is_popup_type(kind));
        }
    }
}

/// Use identical rectangles for the preview and the eventual snapped window,
/// including odd logical widths at fractional scales and nonzero origins.
pub fn tile_rect(area: Rectangle<i32, Logical>, right: bool) -> Rectangle<i32, Logical> {
    tile_rect_fitted(area, right, 0, 0)
}

/// A half of `area`, moving the split so a side wider than half gets its
/// minimum width. The sides only overlap when both minimums can't fit.
pub fn tile_rect_fitted(area: Rectangle<i32, Logical>, right: bool, left_min: i32, right_min: i32) -> Rectangle<i32, Logical> {
    let w = area.size.w;
    let half = w / 2;
    let (left_w, right_w) = if left_min <= half && right_min <= w - half {
        (half, w - half)
    } else if left_min + right_min > w {
        (left_min.min(w), right_min.min(w))
    } else if left_min > half {
        (left_min, w - left_min)
    } else {
        (w - right_min, right_min)
    };
    if right {
        Rectangle::new(area.loc + Point::from((w - right_w, 0)), (right_w, area.size.h).into())
    } else {
        Rectangle::new(area.loc, (left_w, area.size.h).into())
    }
}

fn fit_frame(frame: Rectangle<i32, Logical>, area: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let size = Size::from((frame.size.w.min(area.size.w).max(1), frame.size.h.min(area.size.h).max(1)));
    let loc = Point::from((
        frame.loc.x.clamp(area.loc.x, area.loc.x + (area.size.w - size.w).max(0)),
        frame.loc.y.clamp(area.loc.y, area.loc.y + (area.size.h - size.h).max(0)),
    ));
    Rectangle::new(loc, size)
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn fractional_scale_tiles_cover_the_work_area_without_gaps() {
        for width in [1920, 1536, 1280, 1097, 960, 768] {
            for origin in [(0, 0), (1920, 80), (-1280, -160)] {
                let area = Rectangle::new(origin.into(), (width, 760).into());
                let left = tile_rect(area, false);
                let right = tile_rect(area, true);
                assert_eq!(left.loc, area.loc);
                assert_eq!(right.loc.x, left.loc.x + left.size.w);
                assert_eq!(right.loc.x + right.size.w, area.loc.x + area.size.w);
                assert_eq!(left.size.h, area.size.h);
                assert_eq!(right.size.h, area.size.h);
            }
        }
    }

    #[test]
    fn tiles_move_their_split_for_minimum_widths() {
        let area: Rectangle<i32, Logical> = Rectangle::new((0, 0).into(), (1280, 760).into());
        let pair = |l, r| (tile_rect_fitted(area, false, l, r), tile_rect_fitted(area, true, l, r));
        // Both fit in a half: an even split.
        assert_eq!(pair(500, 300), (tile_rect(area, false), tile_rect(area, true)));
        // One needs more: the other takes exactly what's left, without overlap.
        for (l, r, split) in [(800, 300, 800), (300, 900, 380), (800, 0, 800), (0, 900, 380)] {
            let (left, right) = pair(l, r);
            assert_eq!(left.size.w, split);
            assert_eq!(right.loc.x, split);
            assert_eq!(right.loc.x + right.size.w, 1280);
        }
        // Neither can give way: both stay on screen, overlapping only by the excess.
        let (left, right) = pair(800, 900);
        assert_eq!((left.loc.x, left.size.w), (0, 800));
        assert_eq!((right.loc.x, right.size.w), (380, 900));
    }

    #[test]
    fn scale_changes_keep_floating_and_restore_rectangles_visible() {
        let frame = Rectangle::new((1500, 800).into(), (900, 700).into());
        for origin in [(0, 0), (1920, 80), (-1280, -160)] {
            let area = Rectangle::new(origin.into(), (960, 500).into());
            let fitted = fit_frame(frame, area);
            assert!(area.contains_rect(fitted));
            assert_eq!(fit_frame(fitted, area), fitted);
        }
    }
}

pub fn titlebar_height(window: &Window) -> i32 {
    let st = wstate(window);
    if st.ssd.get() && st.mode.get() != WindowMode::Fullscreen {
        TITLEBAR
    } else {
        0
    }
}

pub fn frame_from_client(window: &Window, client: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let t = titlebar_height(window);
    Rectangle::new(client.loc - Point::from((0, t)), client.size + Size::from((0, t)))
}

/// Minimum and maximum client sizes requested by a toplevel (0 = unbounded).
pub fn size_constraints(window: &Window) -> (Size<i32, Logical>, Size<i32, Logical>) {
    if let Some(toplevel) = window.toplevel() {
        return with_states(toplevel.wl_surface(), |states| {
            let mut data = states.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>();
            let current = data.current();
            (current.min_size, current.max_size)
        });
    }
    if let Some(x11) = window.x11_surface() {
        let min = x11.min_size().unwrap_or_default();
        let max = x11.max_size().unwrap_or_default();
        return (min, max);
    }
    (Size::default(), Size::default())
}
