//! VRR policy and bounded, damage-driven scheduling (no keepalive repaints).

use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

use smithay::reexports::calloop::{
    LoopHandle, RegistrationToken,
    timer::{TimeoutAction, Timer},
};

use crate::config::VrrMode;

pub(super) fn desired(mode: VrrMode, fullscreen: bool) -> bool {
    match mode {
        VrrMode::On => true,
        VrrMode::Off => false,
        VrrMode::Auto => fullscreen,
    }
}

#[derive(Default)]
pub(super) struct Transition {
    wish: Option<(bool, Instant)>,
}

impl Transition {
    /// A stable wish has one absolute deadline, regardless of repaint count.
    pub fn deadline(&mut self, active: bool, want: bool, now: Instant) -> Option<Instant> {
        if active == want {
            self.wish = None;
            return None;
        }
        let since = match self.wish {
            Some((previous, since)) if previous == want => since,
            _ => {
                self.wish = Some((want, now));
                now
            }
        };
        Some(since + if want { Duration::from_millis(600) } else { Duration::from_millis(2500) })
    }
}

/// At most one live source. Cancellation also invalidates a callback that was
/// already dispatched, so it cannot consume a later request on a reused CRTC.
#[derive(Default)]
pub(super) struct OwnedTimer {
    pending: Option<(RegistrationToken, Instant, Rc<Cell<TimerStatus>>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TimerStatus { Pending, Canceled, Fired }

impl OwnedTimer {
    pub fn cancel<D: 'static>(&mut self, handle: &LoopHandle<'static, D>) {
        if let Some((token, _, live)) = self.pending.take()
            && live.get() == TimerStatus::Pending
        {
            live.set(TimerStatus::Canceled);
            // Poll may already have collected this timer's event alongside the
            // event canceling it. Let that dispatch consume the guarded callback
            // before removing the source, otherwise calloop warns about a stale
            // token. A fired source can already have had its slot reused.
            let handle = handle.clone();
            handle.clone().insert_idle(move |_| {
                if live.get() == TimerStatus::Canceled {
                    handle.remove(token);
                }
            });
        }
    }

    pub fn schedule<D: 'static>(
        &mut self,
        handle: &LoopHandle<'static, D>,
        deadline: Instant,
        mut callback: impl FnMut(&mut D) + 'static,
    ) -> Result<(), smithay::reexports::calloop::InsertError<Timer>> {
        if self.pending.as_ref().is_some_and(|(_, old, live)| *old == deadline && live.get() == TimerStatus::Pending) {
            return Ok(());
        }
        self.cancel(handle);
        let live = Rc::new(Cell::new(TimerStatus::Pending));
        let guard = live.clone();
        let token = handle.insert_source(Timer::from_deadline(deadline), move |_, _, data| {
            if guard.replace(TimerStatus::Fired) == TimerStatus::Pending {
                callback(data);
            }
            TimeoutAction::Drop
        })?;
        self.pending = Some((token, deadline, live));
        Ok(())
    }
}

/// Fullscreen commits retain immediate scheduling. Desktop/shell updates are
/// coalesced within one output period, measured from render start so we don't
/// add an entire period after pageflip completion. A quiet output wakes at once.
pub(super) fn redraw_deadline(
    now: Instant,
    last_render: Option<Instant>,
    period: Duration,
    vrr: bool,
    driver_commit: bool,
) -> Option<Instant> {
    if !vrr || driver_commit {
        return None;
    }
    let deadline = last_render? + period;
    (deadline > now).then_some(deadline)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::reexports::calloop::EventLoop;

    #[test]
    fn canceling_an_expired_timer_in_the_same_dispatch_has_no_stale_source_event() {
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
        use tracing_subscriber::{Layer, layer::SubscriberExt};
        struct Warnings(Arc<AtomicUsize>);
        impl<S: tracing::Subscriber> Layer<S> for Warnings {
            fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
                if *event.metadata().level() == tracing::Level::WARN
                    && event.metadata().target() == "calloop::loop_logic"
                {
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        let warnings = Arc::new(AtomicUsize::new(0));
        let subscriber = tracing_subscriber::registry().with(Warnings(warnings.clone()));
        tracing::subscriber::with_default(subscriber, || {
            let mut event_loop: EventLoop<OwnedTimer> = EventLoop::try_new().unwrap();
            let handle = event_loop.handle();
            let cancel_handle = handle.clone();
            let now = Instant::now();
            handle.insert_source(Timer::from_deadline(now - Duration::from_millis(2)), move |_, _, timer| {
                timer.cancel(&cancel_handle);
                TimeoutAction::Drop
            }).unwrap();
            let mut timer = OwnedTimer::default();
            timer.schedule(&handle, now - Duration::from_millis(1), |_| panic!("canceled callback ran")).unwrap();
            event_loop.dispatch(Duration::ZERO, &mut timer).unwrap();
        });
        assert_eq!(warnings.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn explicit_policy_and_fullscreen_auto() {
        for fullscreen in [false, true] {
            assert!(desired(VrrMode::On, fullscreen));
            assert!(!desired(VrrMode::Off, fullscreen));
            assert_eq!(desired(VrrMode::Auto, fullscreen), fullscreen);
        }
    }

    #[test]
    fn debounce_is_stable_and_reversal_restarts_hold() {
        let now = Instant::now();
        let mut transition = Transition::default();
        for ms in 0..600 {
            assert_eq!(transition.deadline(false, true, now + Duration::from_millis(ms)), Some(now + Duration::from_millis(600)));
        }
        assert_eq!(transition.deadline(false, false, now + Duration::from_millis(600)), None);
        assert_eq!(transition.deadline(false, true, now + Duration::from_millis(700)), Some(now + Duration::from_millis(1300)));
        assert_eq!(transition.deadline(true, false, now + Duration::from_millis(1400)), Some(now + Duration::from_millis(3900)));
        assert_eq!(transition.deadline(true, true, now + Duration::from_millis(1500)), None);
    }

    #[test]
    fn desktop_burst_has_fixed_bounded_deadline_and_quiet_wakes_immediately() {
        let now = Instant::now();
        for hz in [60.0, 144.0, 239.99] {
            let period = Duration::from_secs_f64(1.0 / hz);
            for fraction in [0.0, 0.25, 0.75] {
                assert_eq!(redraw_deadline(now + period.mul_f64(fraction), Some(now), period, true, false), Some(now + period));
            }
            assert_eq!(redraw_deadline(now + period, Some(now), period, true, false), None);
            assert_eq!(redraw_deadline(now + Duration::from_secs(1), Some(now), period, true, false), None);
        }
    }

    #[test]
    fn game_preempts_and_fullscreen_shell_keeps_output_refresh_cadence() {
        let now = Instant::now();
        let period = Duration::from_secs_f64(1.0 / 240.0);
        assert_eq!(redraw_deadline(now, Some(now), period, true, false), Some(now + period));
        assert_eq!(redraw_deadline(now, Some(now), period, true, true), None);
        assert_eq!(redraw_deadline(now + period, Some(now), period, true, false), None);
        assert_eq!(redraw_deadline(now, Some(now), period, false, false), None);
        assert_eq!(redraw_deadline(now, None, period, true, false), None);
    }

    #[test]
    fn repeated_wish_registers_only_one_callback() {
        let mut event_loop: EventLoop<usize> = EventLoop::try_new().unwrap();
        let handle = event_loop.handle();
        let mut timer = OwnedTimer::default();
        let deadline = Instant::now();
        for _ in 0..600 {
            timer.schedule(&handle, deadline, |calls| *calls += 1).unwrap();
        }
        let mut calls = 0;
        event_loop.dispatch(Duration::ZERO, &mut calls).unwrap();
        assert_eq!(calls, 1);
        timer.cancel(&handle);
    }

    #[test]
    fn canceled_callback_cannot_consume_replacement_and_outputs_are_independent() {
        let mut event_loop: EventLoop<Vec<&str>> = EventLoop::try_new().unwrap();
        let handle = event_loop.handle();
        let mut first = OwnedTimer::default();
        let mut second = OwnedTimer::default();
        let now = Instant::now();
        first.schedule(&handle, now, |calls| calls.push("stale")).unwrap();
        first.cancel(&handle); // game commit, pause, disconnect or rebuild
        first.schedule(&handle, now, |calls| calls.push("replacement")).unwrap();
        second.schedule(&handle, now, |calls| calls.push("other output")).unwrap();
        let mut calls = Vec::new();
        event_loop.dispatch(Duration::ZERO, &mut calls).unwrap();
        calls.sort_unstable();
        assert_eq!(calls, ["other output", "replacement"]);
        first.schedule(&handle, now, |calls| calls.push("removed output")).unwrap();
        first.cancel(&handle);
        event_loop.dispatch(Duration::ZERO, &mut calls).unwrap();
        assert_eq!(calls.len(), 2);
    }

    #[test]
    fn canceling_fired_timer_does_not_remove_a_reused_registration() {
        let mut event_loop: EventLoop<usize> = EventLoop::try_new().unwrap();
        let handle = event_loop.handle();
        let mut finished = OwnedTimer::default();
        let mut replacement = OwnedTimer::default();
        let now = Instant::now();
        finished.schedule(&handle, now, |calls| *calls += 1).unwrap();
        let mut calls = 0;
        event_loop.dispatch(Duration::ZERO, &mut calls).unwrap();
        replacement.schedule(&handle, now, |calls| *calls += 1).unwrap();
        finished.cancel(&handle);
        event_loop.dispatch(Duration::ZERO, &mut calls).unwrap();
        assert_eq!(calls, 2);
    }
}
