//! X11 interactive resize policy. Smithay owns the sync protocol and its
//! latest-only queue; without sync we pace to the output and wait for repaint.
//!
//! KDE's X11Window::isWaitingForInteractiveResizeSync / ackSync / handleCommitted
//! likewise distinguish an XSync ACK from the following Xwayland buffer commit:
//! https://invent.kde.org/plasma/kwin/-/blob/Plasma/6.3/src/x11window.cpp
//! The no-sync repaint watchdog below is recovery, not the normal resize cadence.

use std::{cell::Cell, time::{Duration, Instant}};

use smithay::{
    desktop::Window,
    reexports::calloop::{RegistrationToken, timer::{TimeoutAction, Timer}},
    utils::{FrameExtents, IsAlive, Logical, Rectangle, SERIAL_COUNTER, Serial, Size},
    wayland::compositor::CompositorHandler,
};

use super::ResizeEdge;
use crate::state::{Lumen, WindowMode, wstate};

// Match Smithay's default sync timeout. Non-sync clients offer no authoritative
// ACK, so a missing/mismatched buffer must not stall the grab indefinitely.
const REPAINT_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Default)]
struct X11Resize {
    session: Cell<Option<Session>>,
    timer: Cell<Option<(Instant, RegistrationToken)>>,
}

#[derive(Clone, Copy)]
struct Session {
    id: Serial,
    edges: ResizeEdge,
    initial: Rectangle<i32, Logical>,
    desired: Size<i32, Logical>,
    submitted: Size<i32, Logical>,
    expected: Size<i32, Logical>,
    last_committed: Size<i32, Logical>,
    interval: Duration,
    next_frame: Instant,
    repaint_deadline: Option<Instant>,
    released_until: Option<Instant>,
    final_anchor_only: bool,
    sync: bool,
}

#[derive(Debug, PartialEq)]
struct Configure {
    rect: Rectangle<i32, Logical>,
    sync: bool,
}

impl Session {
    fn rect(&self, size: Size<i32, Logical>) -> Rectangle<i32, Logical> {
        let mut loc = self.initial.loc;
        if self.edges.left {
            loc.x += self.initial.size.w - size.w;
        }
        if self.edges.top {
            loc.y += self.initial.size.h - size.h;
        }
        Rectangle::new(loc, size)
    }

    fn wake_at(&self) -> Option<Instant> {
        if self.final_anchor_only {
            return None;
        }
        if let Some(deadline) = self.released_until {
            return Some(deadline);
        }
        if self.sync || self.desired == self.submitted {
            return None;
        }
        Some(self.repaint_deadline.unwrap_or(self.next_frame).max(self.next_frame))
    }

    fn record_submission(&mut self, now: Instant) {
        self.submitted = self.desired;
        self.expected = self.desired;
        self.next_frame = now + self.interval;
        self.repaint_deadline = Some(now + REPAINT_TIMEOUT);
    }

    fn poll(&mut self, now: Instant) -> Option<Configure> {
        if self.released_until.is_some() || self.desired == self.submitted {
            return None;
        }
        if !self.sync && self.wake_at().is_some_and(|deadline| now < deadline) {
            return None;
        }
        self.record_submission(now);
        Some(Configure { rect: self.rect(self.desired), sync: self.sync })
    }

    fn finish(&mut self, now: Instant) -> Configure {
        self.record_submission(now);
        self.released_until = Some(now + REPAINT_TIMEOUT);
        // A plain configure cancels Smithay's in-flight sync AND buffered
        // configure, so neither can replay an older size after button release.
        Configure { rect: self.rect(self.desired), sync: false }
    }

    fn committed(&mut self, size: Size<i32, Logical>) -> bool {
        // No-sync has no serial. A changed buffer size is positive repaint
        // progress even if the client applies its own size increments. An old
        // same-sized animation/damage commit is not an acknowledgement.
        if size == self.expected || size != self.last_committed {
            self.repaint_deadline = None;
        }
        self.last_committed = size;
        self.released_until.is_some() && size == self.expected
    }
}

fn expected_size(rect: Rectangle<i32, Logical>, extents: FrameExtents<i32, Logical>, scale: f64) -> Size<i32, Logical> {
    // Mirror send_configure's wire rounding and RendererSurfaceState's logical
    // buffer conversion. Comparing the original request can stall fractional
    // scale clients for the entire watchdog period.
    let buffer_size = (rect + extents).to_physical_precise_round::<_, i32>(scale).size
        .to_f64().to_logical(scale).to_i32_round();
    (Rectangle::from_size(buffer_size) - extents).size
}

impl Lumen {
    pub(super) fn begin_x11_resize(
        &mut self,
        window: &Window,
        edges: ResizeEdge,
        initial: Rectangle<i32, Logical>,
    ) -> Serial {
        self.cancel_x11_resize(window);
        let id = SERIAL_COUNTER.next_serial();
        let interval = self.output_for_window(window).as_ref()
            .map(Self::frame_duration).unwrap_or(Duration::from_secs_f64(1.0 / 60.0));
        let x11 = window.x11_surface().unwrap();
        let _ = x11.set_maximized(false);
        window.user_data().get_or_insert(X11Resize::default).session.set(Some(Session {
            id, edges, initial, desired: initial.size, submitted: initial.size,
            expected: initial.size, last_committed: initial.size,
            interval, next_frame: Instant::now(), repaint_deadline: None,
            released_until: None, final_anchor_only: false, sync: x11.sync_request_supported(),
        }));
        id
    }

    /// Also useful to callers that change a window's mode/position outside a grab.
    pub fn cancel_x11_resize(&mut self, window: &Window) {
        if let Some(resize) = window.user_data().get::<X11Resize>() {
            if resize.session.take().is_some()
                && let Some(x11) = window.x11_surface()
                && (x11.pending_configure().is_some() || x11.buffered_configure().is_some())
            {
                // Clear Smithay's deferred queue too: an old resize must not
                // replay during a subsequent move or mode transition.
                let _ = x11.configure(x11.pending_configure().unwrap_or_else(|| x11.last_configure()));
            }
            if let Some((_, token)) = resize.timer.take() {
                self.loop_handle.remove(token);
            }
        }
    }

    fn x11_resize_session(&mut self, window: &Window) -> Option<Session> {
        if !window.alive() || self.workspace_of(window).is_none()
            || wstate(window).mode.get() != WindowMode::Floating
        {
            self.cancel_x11_resize(window);
            return None;
        }
        window.user_data().get::<X11Resize>()?.session.get()
    }

    /// Smithay sends configure(None) AFTER this handler, which cancels sync and
    /// discards its buffered rect. Preserve our latest target and fall back to
    /// repaint pacing when a client interrupts the protocol with its own request.
    pub fn x11_resize_configure_request(&mut self, window: &Window) -> bool {
        let Some(mut session) = self.x11_resize_session(window) else { return false };
        if session.final_anchor_only {
            self.cancel_x11_resize(window);
            return false;
        }
        if session.sync && session.released_until.is_none() {
            let x11 = window.x11_surface().unwrap();
            let actual = x11.pending_configure().unwrap_or_else(|| x11.last_configure()) - x11.frame_extents();
            session.sync = false;
            session.submitted = actual.size;
            session.expected = actual.size;
            session.repaint_deadline = Some(Instant::now() + REPAINT_TIMEOUT);
            window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
            self.arm_x11_resize(window);
        }
        true
    }

    pub(super) fn update_x11_resize(&mut self, window: &Window, id: Serial, size: Size<i32, Logical>) {
        let Some(mut session) = self.x11_resize_session(window).filter(|s| s.id == id && s.released_until.is_none()) else { return };
        session.desired = size;
        window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
        self.drive_x11_resize(window);
    }

    pub(super) fn finish_x11_resize(&mut self, window: &Window, id: Serial) {
        let Some(mut session) = self.x11_resize_session(window).filter(|s| s.id == id && s.released_until.is_none()) else { return };
        let configure = session.finish(Instant::now());
        window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
        if self.send_x11_resize(window, configure) {
            // Only an actual commit can retire the anchor. The current buffer
            // may happen to match a reversed drag while an intermediate size
            // is still in transit from Xwayland.
            self.arm_x11_resize(window);
        }
    }

    pub fn x11_resize_sync_timeout(&mut self, window: &Window) {
        let Some(mut session) = self.x11_resize_session(window) else { return };
        // Smithay unfreezes commits on timeout, but retains its buffered rect.
        // Clear that queue and use repaint pacing for the remainder of this grab.
        session.sync = false;
        session.record_submission(Instant::now());
        let configure = Configure { rect: session.rect(session.desired), sync: false };
        window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
        if self.send_x11_resize(window, configure) {
            self.arm_x11_resize(window);
        }
    }

    fn send_x11_resize(&mut self, window: &Window, configure: Configure) -> bool {
        let Some(x11) = window.x11_surface() else { return false };
        // Space stores visible geometry, whereas X11 configure sizes include
        // the toolkit's invisible frame/shadow margins.
        let rect = configure.rect + x11.frame_extents();
        let scale = self.xwayland_client.as_ref()
            .map(|client| self.client_compositor_state(client).client_scale()).unwrap_or(1.0);
        let resize = window.user_data().get::<X11Resize>().unwrap();
        if let Some(mut session) = resize.session.get() {
            session.expected = expected_size(configure.rect, x11.frame_extents(), scale);
            resize.session.set(Some(session));
        }
        let result = if configure.sync {
            x11.configure_with_sync(rect, None)
        } else {
            x11.configure(rect)
        };
        if let Err(err) = result {
            tracing::warn!(?err, "X11 resize configure failed");
            self.cancel_x11_resize(window);
            return false;
        }
        true
    }

    fn drive_x11_resize(&mut self, window: &Window) {
        let Some(mut session) = self.x11_resize_session(window) else { return };
        let now = Instant::now();
        if session.released_until.is_some_and(|deadline| now >= deadline) {
            // A client may refuse the final size. Bound geometry ownership so
            // its later legitimate requests aren't ignored forever, but retain
            // the passive anchor for a final buffer arriving after the watchdog.
            session.final_anchor_only = true;
            window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
            self.arm_x11_resize(window);
            return;
        }
        let configure = session.poll(now);
        window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
        if let Some(configure) = configure
            && !self.send_x11_resize(window, configure)
        {
            return;
        }
        self.arm_x11_resize(window);
    }

    fn arm_x11_resize(&mut self, window: &Window) {
        let Some(resize) = window.user_data().get::<X11Resize>() else { return };
        let deadline = resize.session.get().and_then(|s| s.wake_at());
        if resize.timer.get().map(|(deadline, _)| deadline) == deadline {
            return;
        }
        if let Some((_, token)) = resize.timer.take() {
            self.loop_handle.remove(token);
        }
        let Some(deadline) = deadline else { return };
        let id = resize.session.get().unwrap().id;
        let target = window.clone();
        match self.loop_handle.insert_source(Timer::from_deadline(deadline), move |_, _, state| {
            let resize = target.user_data().get::<X11Resize>().unwrap();
            if resize.session.get().is_some_and(|s| s.id == id) {
                resize.timer.set(None);
                state.drive_x11_resize(&target);
            }
            TimeoutAction::Drop
        }) {
            Ok(token) => resize.timer.set(Some((deadline, token))),
            Err(err) => {
                tracing::warn!(?err, "failed to schedule X11 resize");
                self.cancel_x11_resize(window);
            }
        }
    }

    pub(super) fn commit_x11_resize(&mut self, window: &Window) {
        let Some(mut session) = self.x11_resize_session(window) else { return };
        let size = window.geometry().size;
        if let Some(ws) = self.workspace_of(window) {
            self.workspaces[ws].map_element(window.clone(), session.rect(size).loc, false);
        }
        if session.committed(size) {
            self.cancel_x11_resize(window);
        } else {
            window.user_data().get::<X11Resize>().unwrap().session.set(Some(session));
            self.drive_x11_resize(window);
        }
        self.queue_redraw_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(now: Instant, sync: bool) -> Session {
        Session {
            id: Serial::from(1),
            edges: ResizeEdge { top: true, left: true, bottom: false, right: false },
            initial: Rectangle::new((100, 200).into(), (800, 600).into()),
            desired: (800, 600).into(), submitted: (800, 600).into(),
            expected: (800, 600).into(), last_committed: (800, 600).into(),
            interval: Duration::from_millis(16), next_frame: now,
            repaint_deadline: None, released_until: None, final_anchor_only: false, sync,
        }
    }

    #[test]
    fn thousand_hz_motion_is_coalesced_to_repaint_and_output_rate() {
        let now = Instant::now();
        let mut s = session(now, false);
        let mut sent = 0;
        for ms in 0..1000 {
            s.desired.w = 801 + ms;
            if ms % 50 == 0 {
                s.committed(s.submitted);
            }
            if let Some(configure) = s.poll(now + Duration::from_millis(ms as u64)) {
                assert!(!configure.sync);
                assert_eq!(configure.rect.size.w, 801 + ms);
                sent += 1;
            }
        }
        assert_eq!(sent, 20);
        assert_eq!(s.finish(now + Duration::from_secs(1)).rect.size.w, 1800);
    }

    #[test]
    fn fast_repaints_still_respect_output_frame_interval() {
        let now = Instant::now();
        let mut s = session(now, false);
        s.desired.w += 10;
        assert!(s.poll(now).is_some());
        s.committed(s.submitted);
        s.desired.w += 10;
        assert_eq!(s.wake_at(), Some(now + s.interval));
        assert!(s.poll(now + Duration::from_millis(15)).is_none());
        assert!(s.poll(now + s.interval).is_some());
    }

    #[test]
    fn latest_motion_drains_without_another_pointer_event() {
        let now = Instant::now();
        let mut s = session(now, false);
        s.desired.w = 900;
        s.poll(now).unwrap();
        s.desired.w = 1000;
        // An old buffer cannot release the outstanding request.
        s.committed((800, 600).into());
        assert!(s.poll(now + Duration::from_millis(100)).is_none());
        s.committed((900, 600).into());
        assert_eq!(s.poll(now + Duration::from_millis(100)).unwrap().rect.size.w, 1000);
    }

    #[test]
    fn missing_repaint_has_bounded_recovery() {
        let now = Instant::now();
        let mut s = session(now, false);
        s.desired.w = 900;
        s.poll(now).unwrap();
        s.desired.w = 1000;
        assert_eq!(s.wake_at(), Some(now + REPAINT_TIMEOUT));
        assert_eq!(s.poll(now + REPAINT_TIMEOUT).unwrap().rect.size.w, 1000);
    }

    #[test]
    fn sync_updates_go_to_smithays_queue_and_release_cancels_it() {
        let now = Instant::now();
        let mut s = session(now, true);
        s.desired.w = 900;
        assert!(s.poll(now).unwrap().sync);
        s.desired.w = 1000;
        assert!(s.poll(now).unwrap().sync);
        assert_eq!(s.wake_at(), None);
        assert!(s.poll(now).is_none()); // duplicate
        let final_configure = s.finish(now);
        assert!(!final_configure.sync);
        assert_eq!(final_configure.rect, Rectangle::new((-100, 200).into(), (1000, 600).into()));
        assert!(!s.committed((900, 600).into()));
        assert!(s.committed((1000, 600).into()));
        assert!(s.poll(now + REPAINT_TIMEOUT).is_none());
    }

    #[test]
    fn final_no_sync_configure_bypasses_pacing_and_keeps_anchor_until_commit() {
        let now = Instant::now();
        let mut s = session(now, false);
        s.desired = (900, 650).into();
        s.poll(now).unwrap();
        s.desired = (950, 700).into();
        assert!(s.poll(now).is_none());
        let final_configure = s.finish(now);
        assert_eq!(final_configure.rect, Rectangle::new((-50, 100).into(), (950, 700).into()));
        assert_eq!(s.rect((900, 650).into()).loc, (0, 150).into());
        assert!(!s.committed((900, 650).into()));
        assert!(s.committed((950, 700).into()));
    }

    #[test]
    fn every_edge_anchors_to_committed_size_on_negative_coordinate_output() {
        let now = Instant::now();
        for edge in [
            smithay::xwayland::xwm::ResizeEdge::Top,
            smithay::xwayland::xwm::ResizeEdge::TopRight,
            smithay::xwayland::xwm::ResizeEdge::Right,
            smithay::xwayland::xwm::ResizeEdge::BottomRight,
            smithay::xwayland::xwm::ResizeEdge::Bottom,
            smithay::xwayland::xwm::ResizeEdge::BottomLeft,
            smithay::xwayland::xwm::ResizeEdge::Left,
            smithay::xwayland::xwm::ResizeEdge::TopLeft,
        ] {
            let mut s = session(now, false);
            s.edges = edge.into();
            s.initial.loc = (-1500, -700).into();
            let rect = s.rect((1000, 750).into());
            assert_eq!(rect.loc.x, if s.edges.left { -1700 } else { -1500 });
            assert_eq!(rect.loc.y, if s.edges.top { -850 } else { -700 });
        }
    }

    #[test]
    fn reversing_to_submitted_size_drops_unsent_motion() {
        let now = Instant::now();
        let mut s = session(now, false);
        s.desired.w = 900;
        s.poll(now).unwrap();
        s.desired.w = 1000;
        assert!(s.wake_at().is_some());
        s.desired.w = 900;
        assert!(s.wake_at().is_none());
        assert!(s.poll(now + REPAINT_TIMEOUT).is_none());
    }

    #[test]
    fn fractional_wire_rounding_and_frame_extents_do_not_stall_repaints() {
        let now = Instant::now();
        let extents = FrameExtents::new(7, 9, 11, 13);
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let mut s = session(now, false);
            for ms in (0..1000).step_by(20) {
                s.desired.w += 1;
                s.desired.h += 1;
                let configure = s.poll(now + Duration::from_millis(ms)).unwrap();
                s.expected = expected_size(configure.rect, extents, scale);
                s.committed(s.expected);
                assert!(s.repaint_deadline.is_none());
            }
        }
    }

    #[test]
    fn constrained_repaints_make_progress_without_waiting_for_watchdog() {
        let now = Instant::now();
        let mut s = session(now, false);
        for ms in (0..1000).step_by(50) {
            s.desired.w += 13;
            s.poll(now + Duration::from_millis(ms)).unwrap();
            // Client renders to an 8-pixel size increment.
            s.committed((s.submitted.w / 8 * 8, s.submitted.h).into());
            assert!(s.repaint_deadline.is_none());
        }
    }

    #[test]
    fn final_anchor_survives_timeout_without_owning_future_client_requests() {
        let now = Instant::now();
        let mut s = session(now, false);
        s.desired = (950, 700).into();
        s.finish(now);
        // The timer expires geometry ownership, not the late-buffer anchor.
        s.final_anchor_only = true;
        assert!(s.wake_at().is_none());
        assert!(s.poll(now + REPAINT_TIMEOUT).is_none());
        assert_eq!(s.rect(s.desired).loc, (-50, 100).into());
        assert!(s.committed((950, 700).into()));
    }
}
