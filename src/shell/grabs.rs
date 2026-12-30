//! Interactive move and resize.

#[path = "x11_resize.rs"]
mod x11_resize;

use smithay::{
    desktop::Window,
    input::{
        Seat,
        pointer::{
            AxisFrame, ButtonEvent, Focus, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
            GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent,
            GestureSwipeUpdateEvent, GrabStartData, MotionEvent, PointerGrab, PointerInnerHandle,
            RelativeMotionEvent,
        },
    },
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{IsAlive, Logical, Point, Rectangle, SERIAL_COUNTER, Serial, Size},
    xwayland::xwm::ResizeEdge as X11ResizeEdge,
};

use crate::{
    focus::PointerFocusTarget,
    shell::{size_constraints, titlebar_height},
    state::{Lumen, WindowMode, wstate},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResizeEdge {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl ResizeEdge {
    pub fn is_empty(self) -> bool {
        !(self.top || self.bottom || self.left || self.right)
    }

    fn xdg(self) -> xdg_toplevel::ResizeEdge {
        use xdg_toplevel::ResizeEdge as E;
        match (self.top, self.bottom, self.left, self.right) {
            (true, _, true, _) => E::TopLeft,
            (true, _, _, true) => E::TopRight,
            (_, true, true, _) => E::BottomLeft,
            (_, true, _, true) => E::BottomRight,
            (true, ..) => E::Top,
            (_, true, ..) => E::Bottom,
            (_, _, true, _) => E::Left,
            (_, _, _, true) => E::Right,
            _ => E::None,
        }
    }

    pub fn cursor(self) -> smithay::input::pointer::CursorIcon {
        use smithay::input::pointer::CursorIcon as C;
        match self.xdg() {
            xdg_toplevel::ResizeEdge::TopLeft => C::NwResize,
            xdg_toplevel::ResizeEdge::TopRight => C::NeResize,
            xdg_toplevel::ResizeEdge::BottomLeft => C::SwResize,
            xdg_toplevel::ResizeEdge::BottomRight => C::SeResize,
            xdg_toplevel::ResizeEdge::Top => C::NResize,
            xdg_toplevel::ResizeEdge::Bottom => C::SResize,
            xdg_toplevel::ResizeEdge::Left => C::WResize,
            xdg_toplevel::ResizeEdge::Right => C::EResize,
            _ => C::Default,
        }
    }
}

impl From<xdg_toplevel::ResizeEdge> for ResizeEdge {
    fn from(e: xdg_toplevel::ResizeEdge) -> Self {
        use xdg_toplevel::ResizeEdge as E;
        ResizeEdge {
            top: matches!(e, E::Top | E::TopLeft | E::TopRight),
            bottom: matches!(e, E::Bottom | E::BottomLeft | E::BottomRight),
            left: matches!(e, E::Left | E::TopLeft | E::BottomLeft),
            right: matches!(e, E::Right | E::TopRight | E::BottomRight),
        }
    }
}

impl From<X11ResizeEdge> for ResizeEdge {
    fn from(e: X11ResizeEdge) -> Self {
        use X11ResizeEdge as E;
        ResizeEdge {
            top: matches!(e, E::Top | E::TopLeft | E::TopRight),
            bottom: matches!(e, E::Bottom | E::BottomLeft | E::BottomRight),
            left: matches!(e, E::Left | E::TopLeft | E::BottomLeft),
            right: matches!(e, E::Right | E::TopRight | E::BottomRight),
        }
    }
}

/// Where a dragged window would snap if released now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapTarget {
    Maximize,
    Left,
    Right,
}

impl Lumen {
    pub(crate) fn finish_layout_grab(&mut self) {
        let pointer = self.pointer.clone();
        if pointer.is_grabbed() {
            pointer.unset_grab(self, SERIAL_COUNTER.next_serial(),
                smithay::backend::input::InputTime::from_millis(self.start_time.elapsed().as_millis() as u32));
        }
    }

    pub fn start_move(&mut self, seat: &Seat<Lumen>, window: &Window, serial: Option<Serial>) {
        if !window.alive() { return; }
        let Some(pointer) = seat.get_pointer() else {
            return;
        };
        let start_data = match serial {
            Some(serial) if pointer.has_grab(serial) => pointer.grab_start_data(),
            Some(_) => None,
            None => pointer.grab_start_data().or_else(|| {
                Some(GrabStartData {
                    focus: None,
                    button: 0x110,
                    location: pointer.current_location(),
                })
            }),
        };
        let Some(mut start_data) = start_data else {
            return;
        };
        if wstate(window).mode.get() == WindowMode::Fullscreen {
            return;
        }
        self.cancel_x11_resize(window);
        if let Some(anchor) = window.user_data().get::<ResizeAnchor>() {
            anchor.rect.set(None);
            anchor.final_serial.set(None);
        }
        // Dragging a maximized/tiled window restores it under the cursor.
        let pos = pointer.current_location();
        start_data.location = pos;
        if wstate(window).mode.get() != WindowMode::Floating {
            let actual = self.frame_rect(window).unwrap_or_default();
            let old = wstate(window).anim.get().map(|a| a.shown(actual.to_f64())).unwrap_or(actual.to_f64());
            // The size it returns to; the client hasn't shrunk yet, so the
            // current geometry would put the window far from the cursor.
            let restored = wstate(window).restore.get().map(|r| r.size).unwrap_or(actual.size);
            self.set_window_mode(window, WindowMode::Floating);
            let fx = ((pos.x - old.loc.x) / old.size.w.max(1.0)).clamp(0.0, 1.0);
            let grab_y = (pos.y - old.loc.y).clamp(0.0, (restored.h as f64 - 1.0).max(0.0));
            let loc: Point<i32, Logical> = (
                (pos.x - fx * restored.w as f64).round() as i32,
                (pos.y - grab_y).round() as i32,
            )
                .into();
            if let Some(ws) = self.workspace_of(window) {
                let t = titlebar_height(window);
                self.workspaces[ws].map_element(window.clone(), loc + Point::from((0, t)), false);
            }
            if let Some(mut anim) = wstate(window).anim.get() {
                anim.to = Some(Rectangle::new(loc, restored).to_f64());
                wstate(window).anim.set(Some(anim));
            }
        }
        let Some(initial) = self.frame_rect(window) else {
            return;
        };
        self.focus_window(Some(window));
        let grab = MoveGrab {
            start_data,
            window: window.clone(),
            initial_loc: initial.loc,
            location: pos,
            snap: None,
            x11_sent: None,
        };
        pointer.set_grab(self, grab, serial.unwrap_or_else(|| SERIAL_COUNTER.next_serial()), Focus::Clear);
    }

    pub fn start_resize(&mut self, seat: &Seat<Lumen>, window: &Window, edges: ResizeEdge, serial: Option<Serial>) {
        if edges.is_empty() || !window.alive() {
            return;
        }
        let Some(pointer) = seat.get_pointer() else {
            return;
        };
        let start_data = match serial {
            Some(serial) if pointer.has_grab(serial) => pointer.grab_start_data(),
            Some(_) => None,
            None => pointer.grab_start_data().or_else(|| {
                Some(GrabStartData {
                    focus: None,
                    button: 0x110,
                    location: pointer.current_location(),
                })
            }),
        };
        let Some(start_data) = start_data else {
            return;
        };
        if wstate(window).mode.get() == WindowMode::Fullscreen {
            return;
        }
        if wstate(window).mode.get() != WindowMode::Floating {
            // Resizing a maximized window keeps its current size as the new float size.
            wstate(window).mode.set(WindowMode::Floating);
            wstate(window).restore.set(None);
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Maximized);
                    s.states.unset(xdg_toplevel::State::TiledLeft);
                    s.states.unset(xdg_toplevel::State::TiledRight);
                    s.states.unset(xdg_toplevel::State::TiledTop);
                    s.states.unset(xdg_toplevel::State::TiledBottom);
                });
            }
        }
        let Some(ws) = self.workspace_of(window) else {
            return;
        };
        let Some(loc) = self.workspaces[ws].element_location(window) else {
            return;
        };
        let initial = Rectangle::new(loc, window.geometry().size);
        wstate(window).anim.set(None);
        let x11_resize = window.x11_surface().map(|_| self.begin_x11_resize(window, edges, initial));
        if let Some(t) = window.toplevel() {
            let anchor = window.user_data().get_or_insert(ResizeAnchor::default);
            anchor.rect.set(Some((edges, initial)));
            anchor.final_serial.set(None);
            t.with_pending_state(|s| s.states.set(xdg_toplevel::State::Resizing));
            t.send_pending_configure();
        }
        self.focus_window(Some(window));
        self.cursor.set_override(Some(edges.cursor()));
        let grab = ResizeGrab {
            start_data,
            window: window.clone(),
            edges,
            initial,
            last_size: initial.size,
            x11_resize,
        };
        pointer.set_grab(self, grab, serial.unwrap_or_else(|| SERIAL_COUNTER.next_serial()), Focus::Clear);
    }

    /// Called on commit: keeps the opposite edge fixed while resizing from the top/left.
    pub fn resize_commit_fixup(&mut self, window: &Window) {
        if window.x11_surface().is_some() {
            self.commit_x11_resize(window);
            return;
        }
        let Some(data) = window.user_data().get::<ResizeAnchor>() else {
            return;
        };
        let Some(anchor) = data.rect.get() else {
            return;
        };
        let Some(ws) = self.workspace_of(window) else {
            return;
        };
        let Some(mut loc) = self.workspaces[ws].element_location(window) else {
            return;
        };
        let size = window.geometry().size;
        let (edges, initial) = anchor;
        if edges.left {
            loc.x = initial.loc.x + initial.size.w - size.w;
        }
        if edges.top {
            loc.y = initial.loc.y + initial.size.h - size.h;
        }
        self.workspaces[ws].map_element(window.clone(), loc, false);
        if let Some(toplevel) = window.toplevel() {
            let acked = toplevel.with_cached_state(|s| s.last_acked.as_ref().map(|c| c.serial));
            let mut pace = data.pace.get();
            if let Some(size) = acked.and_then(|acked| pace.answered(acked)) {
                toplevel.with_pending_state(|s| s.size = Some(size));
                if let Some(serial) = toplevel.send_pending_configure() {
                    pace.sent(serial, std::time::Instant::now());
                }
            }
            data.pace.set(pace);
        }
        if let (Some(serial), Some(toplevel)) = (data.final_serial.get(), window.toplevel()) {
            let committed = toplevel.with_cached_state(|s| s.last_acked.as_ref().map(|c| c.serial));
            if committed.is_some_and(|ack| ack >= serial) {
                data.rect.set(None);
                data.final_serial.set(None);
            }
        }
    }
}

/// The resize edges and starting client rect of an in-progress resize.
#[derive(Default)]
pub struct ResizeAnchor {
    rect: std::cell::Cell<Option<(ResizeEdge, Rectangle<i32, Logical>)>>,
    final_serial: std::cell::Cell<Option<Serial>>,
    pace: std::cell::Cell<ResizePace>,
}

/// How long a client may leave a size unanswered before it's sent a newer one anyway.
const RESIZE_PATIENCE: std::time::Duration = std::time::Duration::from_millis(250);

/// Sends a client one size at a time. Without this a slow client works through
/// a growing backlog of old sizes, and its window falls behind the pointer.
#[derive(Clone, Copy, Default)]
struct ResizePace {
    awaiting: Option<(Serial, std::time::Instant)>,
    queued: Option<Size<i32, Logical>>,
}

impl ResizePace {
    /// Whether a new size can go out now. If not, it's kept until the client answers.
    fn offer(&mut self, size: Size<i32, Logical>, now: std::time::Instant) -> bool {
        let waiting = self.awaiting.is_some_and(|(_, sent)| now.saturating_duration_since(sent) < RESIZE_PATIENCE);
        self.queued = waiting.then_some(size);
        !waiting
    }

    fn sent(&mut self, serial: Serial, now: std::time::Instant) {
        self.awaiting = Some((serial, now));
    }

    /// The client has drawn up to `acked`. Returns the newest size still to send.
    fn answered(&mut self, acked: Serial) -> Option<Size<i32, Logical>> {
        if self.awaiting.is_some_and(|(serial, _)| acked >= serial) {
            self.awaiting = None;
            return self.queued.take();
        }
        None
    }
}

#[cfg(test)]
mod resize_pace_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_slow_client_only_gets_the_newest_size() {
        let now = Instant::now();
        let mut pace = ResizePace::default();
        assert!(pace.offer((800, 600).into(), now));
        pace.sent(Serial::from(1), now);
        assert!(!pace.offer((700, 500).into(), now));
        assert!(!pace.offer((600, 400).into(), now));
        assert_eq!(pace.answered(Serial::from(0)), None);
        assert_eq!(pace.answered(Serial::from(1)), Some((600, 400).into()));
        assert_eq!(pace.answered(Serial::from(1)), None);
    }

    #[test]
    fn a_client_that_never_answers_cant_freeze_the_resize() {
        let now = Instant::now();
        let mut pace = ResizePace::default();
        pace.sent(Serial::from(1), now);
        assert!(!pace.offer((700, 500).into(), now + Duration::from_millis(100)));
        assert!(pace.offer((600, 400).into(), now + RESIZE_PATIENCE));
    }
}

impl ResizeAnchor {
    pub(crate) fn clear(&self) {
        self.rect.set(None);
        self.final_serial.set(None);
        self.pace.set(ResizePace::default());
    }
}

pub struct MoveGrab {
    start_data: GrabStartData<Lumen>,
    window: Window,
    initial_loc: Point<i32, Logical>,
    // unset runs with Smithay's pointer mutex held. Use the last motion
    // position there; PointerHandle::current_location would lock it again.
    location: Point<f64, Logical>,
    snap: Option<SnapTarget>,
    /// X11 clients only learn their position occasionally while moving:
    /// every ConfigureNotify makes some (Steam, Electron) re-layout.
    x11_sent: Option<std::time::Instant>,
}

/// How often X11 clients hear about a move in progress.
const X11_MOVE_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

impl MoveGrab {
    fn snap_target(data: &Lumen, pos: Point<f64, Logical>) -> Option<SnapTarget> {
        let output = data.output_under(pos)?;
        let geo = data.output_geometry(&output)?;
        let edge = 4.0;
        if pos.y <= geo.loc.y as f64 + edge {
            Some(SnapTarget::Maximize)
        } else if pos.x <= geo.loc.x as f64 + edge {
            Some(SnapTarget::Left)
        } else if pos.x >= (geo.loc.x + geo.size.w) as f64 - edge {
            Some(SnapTarget::Right)
        } else {
            None
        }
    }
}

impl PointerGrab<Lumen> for MoveGrab {
    fn motion(
        &mut self,
        data: &mut Lumen,
        handle: &mut PointerInnerHandle<'_, Lumen>,
        _focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        self.location = event.location;
        if !self.window.alive() {
            return;
        }
        let delta = event.location - self.start_data.location;
        let loc: Point<i32, Logical> = (self.initial_loc.to_f64() + delta).to_i32_round();
        if let Some(before) = data.frame_rect(&self.window)
            && let Some(mut anim) = wstate(&self.window).anim.get()
        {
            anim.translate((loc - before.loc).to_f64());
            wstate(&self.window).anim.set(Some(anim));
        }
        if let Some(ws) = data.workspace_of(&self.window) {
            let t = titlebar_height(&self.window);
            data.workspaces[ws].map_element(self.window.clone(), loc + Point::from((0, t)), false);
            if self.window.x11_surface().is_some()
                && self.x11_sent.is_none_or(|t| t.elapsed() >= X11_MOVE_INTERVAL)
            {
                self.x11_sent = Some(std::time::Instant::now());
                data.configure_x11_position(&self.window, loc + Point::from((0, t)));
            }
        }
        let snap = Self::snap_target(data, event.location);
        self.snap = snap;
        // The output or its scale may change while the target remains Right,
        // Left, or Maximize. Ui avoids redraws when the rectangle is unchanged.
        data.ui.set_snap_preview(snap.and_then(|s| {
                let output = data.output_under(event.location)?;
                let area = data.work_area(&output);
                Some(match s {
                    SnapTarget::Maximize => area,
                    SnapTarget::Left => data.tile_target(&self.window, WindowMode::TiledLeft, &output),
                    SnapTarget::Right => data.tile_target(&self.window, WindowMode::TiledRight, &output),
                })
        }));
        data.queue_redraw_all();
    }

    fn relative_motion(
        &mut self,
        data: &mut Lumen,
        handle: &mut PointerInnerHandle<'_, Lumen>,
        focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &ButtonEvent) {
        handle.button(data, event);
        if handle.current_pressed().is_empty() {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn axis(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, details: AxisFrame) {
        handle.axis(data, details)
    }

    fn frame(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureSwipeBeginEvent) {
        handle.gesture_swipe_begin(data, event)
    }
    fn gesture_swipe_update(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureSwipeUpdateEvent) {
        handle.gesture_swipe_update(data, event)
    }
    fn gesture_swipe_end(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureSwipeEndEvent) {
        handle.gesture_swipe_end(data, event)
    }
    fn gesture_pinch_begin(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GesturePinchBeginEvent) {
        handle.gesture_pinch_begin(data, event)
    }
    fn gesture_pinch_update(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GesturePinchUpdateEvent) {
        handle.gesture_pinch_update(data, event)
    }
    fn gesture_pinch_end(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GesturePinchEndEvent) {
        handle.gesture_pinch_end(data, event)
    }
    fn gesture_hold_begin(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureHoldBeginEvent) {
        handle.gesture_hold_begin(data, event)
    }
    fn gesture_hold_end(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureHoldEndEvent) {
        handle.gesture_hold_end(data, event)
    }

    fn start_data(&self) -> &GrabStartData<Lumen> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut Lumen) {
        data.ui.set_snap_preview(None);
        // Tell X11 clients where a normal move ended. A snap is committed by
        // set_window_mode below; sending this stale floating geometry first
        // gives Steam a chance to race the maximize configure with (0, 0).
        if self.snap.is_none()
            && let Some(loc) = data.workspace_of(&self.window).and_then(|ws| data.workspaces[ws].element_location(&self.window))
        {
            data.configure_x11_position(&self.window, loc);
        }
        let mode = match self.snap {
            Some(SnapTarget::Maximize) => Some(WindowMode::Maximized),
            Some(SnapTarget::Left) => Some(WindowMode::TiledLeft),
            Some(SnapTarget::Right) => Some(WindowMode::TiledRight),
            None => None,
        };
        if let Some(mode) = mode {
            // Remember where it was dropped so un-snapping returns near the cursor.
            let rect = wstate(&self.window).anim.get().and_then(|a| a.to)
                .map(|r| r.to_i32_round()).or_else(|| data.frame_rect(&self.window));
            if let Some(output) = data.output_under(self.location) {
                data.set_window_mode_on_output(&self.window, mode, &output);
            }
            if rect.is_some() {
                wstate(&self.window).restore.set(rect);
            }
        }
        data.queue_redraw_all();
    }
}

pub struct ResizeGrab {
    start_data: GrabStartData<Lumen>,
    window: Window,
    edges: ResizeEdge,
    initial: Rectangle<i32, Logical>,
    last_size: Size<i32, Logical>,
    x11_resize: Option<Serial>,
}

impl PointerGrab<Lumen> for ResizeGrab {
    fn motion(
        &mut self,
        data: &mut Lumen,
        handle: &mut PointerInnerHandle<'_, Lumen>,
        _focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        if !self.window.alive() || data.workspace_of(&self.window).is_none() {
            handle.unset_grab(self, data, event.serial, event.time, true);
            return;
        }
        let delta = event.location - self.start_data.location;
        let mut w = self.initial.size.w as f64;
        let mut h = self.initial.size.h as f64;
        if self.edges.left {
            w -= delta.x;
        } else if self.edges.right {
            w += delta.x;
        }
        if self.edges.top {
            h -= delta.y;
        } else if self.edges.bottom {
            h += delta.y;
        }
        let (min, max) = size_constraints(&self.window);
        let min_w = min.w.max(64) as f64;
        let min_h = min.h.max(48) as f64;
        let max_w = if max.w > 0 { (max.w as f64).max(min_w) } else { f64::MAX };
        let max_h = if max.h > 0 { (max.h as f64).max(min_h) } else { f64::MAX };
        let size: Size<i32, Logical> = (w.clamp(min_w, max_w) as i32, h.clamp(min_h, max_h) as i32).into();
        if size == self.last_size {
            return;
        }
        self.last_size = size;

        if let Some(toplevel) = self.window.toplevel() {
            let now = std::time::Instant::now();
            let anchor = self.window.user_data().get_or_insert(ResizeAnchor::default);
            let mut pace = anchor.pace.get();
            if pace.offer(size, now) {
                toplevel.with_pending_state(|s| {
                    s.size = Some(size);
                    s.states.set(xdg_toplevel::State::Resizing);
                });
                if let Some(serial) = toplevel.send_pending_configure() {
                    pace.sent(serial, now);
                }
            }
            anchor.pace.set(pace);
        } else if let Some(id) = self.x11_resize {
            data.update_x11_resize(&self.window, id, size);
        }
        data.queue_redraw_all();
    }

    fn relative_motion(
        &mut self,
        data: &mut Lumen,
        handle: &mut PointerInnerHandle<'_, Lumen>,
        focus: Option<(PointerFocusTarget, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &ButtonEvent) {
        handle.button(data, event);
        if handle.current_pressed().is_empty() {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn axis(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, details: AxisFrame) {
        handle.axis(data, details)
    }

    fn frame(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureSwipeBeginEvent) {
        handle.gesture_swipe_begin(data, event)
    }
    fn gesture_swipe_update(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureSwipeUpdateEvent) {
        handle.gesture_swipe_update(data, event)
    }
    fn gesture_swipe_end(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureSwipeEndEvent) {
        handle.gesture_swipe_end(data, event)
    }
    fn gesture_pinch_begin(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GesturePinchBeginEvent) {
        handle.gesture_pinch_begin(data, event)
    }
    fn gesture_pinch_update(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GesturePinchUpdateEvent) {
        handle.gesture_pinch_update(data, event)
    }
    fn gesture_pinch_end(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GesturePinchEndEvent) {
        handle.gesture_pinch_end(data, event)
    }
    fn gesture_hold_begin(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureHoldBeginEvent) {
        handle.gesture_hold_begin(data, event)
    }
    fn gesture_hold_end(&mut self, data: &mut Lumen, handle: &mut PointerInnerHandle<'_, Lumen>, event: &GestureHoldEndEvent) {
        handle.gesture_hold_end(data, event)
    }

    fn start_data(&self) -> &GrabStartData<Lumen> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut Lumen) {
        if !self.window.alive() {
            data.cursor.set_override(None);
            return;
        }
        if let Some(id) = self.x11_resize {
            data.finish_x11_resize(&self.window, id);
        }
        data.cursor.set_override(None);
        if let Some(toplevel) = self.window.toplevel() {
            toplevel.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Resizing);
                s.size = Some(self.last_size);
            });
            let serial = toplevel.send_configure();
            if let Some(anchor) = self.window.user_data().get::<ResizeAnchor>() {
                anchor.final_serial.set(Some(serial));
                anchor.pace.set(ResizePace::default());
            }
        }
        // The last client buffer may arrive after release. The commit handler
        // retires the anchor only once that final configure is acknowledged.
        data.queue_redraw_all();
    }
}
