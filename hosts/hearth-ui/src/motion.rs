//! Motion for every Hearth app (the owner, Dec 3, 2026: "EVERYTHING must work and look nice with good animations"):
//! one set of timings (quick 140 ms, normal 180 ms, slow 260 ms) and one easing (OutCubic, the one Mantel's QML uses
//! for things coming into place), so the desktop and the apps move alike. Liquid Glass (the owner, Dec 12, 2026: "I
//! want it to have animations like liquid glass") adds a spring next to it ([`spring`], [`SPRING`] ms, the same curve
//! as Mantel's Theme.qml): damped, with a slight overshoot, for glass that grows, squishes and settles.
//!
//! * [`Motion`]: an app's moving values by name ("page", "dd:sound", "toggle:mic"…), each going from where it is to
//!   where it's sent over its time. Light at rest (red flag: never lag): [`Motion::subscription`] asks for frames only
//!   while something moves, and nothing at all after.
//! * **Reduce motion** (Settings › Accessibility, desktop.json `reduceMotion`): everything arrives at once.
//! * Helpers that use a 0..1 value: [`rise`] (a page or panel coming up into place), [`open`] (a list or drop-down
//!   opening to its height), [`mix`] (a colour on its way to another), and [`press`]: a button that lights when the
//!   pointer is over it and darkens while pressed (iced's own states: nothing to keep).

use iced::widget::{button, container};
use iced::{Background, Border, Color, Element, Length, Padding, Subscription, Theme};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The timings.
pub const QUICK: u64 = 140;
pub const NORMAL: u64 = 180;
pub const SLOW: u64 = 260;

/// OutCubic: fast at first, settling softly (QML's Easing.OutCubic).
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// The spring's time: long enough to settle after its small overshoot.
pub const SPRING: u64 = 420;

/// The spring (Liquid Glass): a damped spring (damping 0.72, so about 4 % overshoot) that has settled by t = 1, and is
/// exactly 1 from there on. The same curve as Mantel's Theme.qml (springCurve), so glass moves alike everywhere.
pub fn spring(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let (zeta, w) = (0.72_f32, 6.8_f32);
    let wd = w * (1.0 - zeta * zeta).sqrt();
    1.0 - (-zeta * w * t).exp() * ((wd * t).cos() + (zeta * w / wd) * (wd * t).sin())
}

/// Which curve a moving value follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// OutCubic: things coming into place.
    Out,
    /// The spring: glass growing into a panel, a press springing back.
    Spring,
}

/// The person's Reduce motion (desktop.json `reduceMotion`; HEARTH_REDUCE_MOTION=1 for tests and CI's pictures).
pub fn reduced() -> bool {
    if let Ok(v) = std::env::var("HEARTH_REDUCE_MOTION") {
        return v == "1";
    }
    std::fs::read(crate::theme::desktop_json())
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .map(|v| v["reduceMotion"] == true)
        .unwrap_or(false)
}

// Reduce motion as last read with the look (glass::refresh), so widgets that check it on every frame don't read
// desktop.json each time: 0 not read yet, 1 off, 2 on.
static REDUCED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Reduce motion, read once and again whenever the look is loaded (HEARTH_REDUCE_MOTION wins, as [`reduced`]).
pub fn reduced_cached() -> bool {
    if let Ok(v) = std::env::var("HEARTH_REDUCE_MOTION") {
        return v == "1";
    }
    match REDUCED.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {
            let r = reduced();
            set_reduced_cached(r);
            r
        }
        v => v == 2,
    }
}

pub fn set_reduced_cached(on: bool) {
    REDUCED.store(if on { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy)]
struct Anim {
    from: f32,
    to: f32,
    start: Instant,
    dur: Duration,
    curve: Curve,
}

impl Anim {
    fn at(&self, now: Instant) -> f32 {
        let d = self.dur.as_secs_f32();
        if d <= 0.0 {
            return self.to;
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32() / d;
        let k = if self.curve == Curve::Spring { spring(t) } else { ease(t) };
        self.from + (self.to - self.from) * k
    }
    fn done(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) >= self.dur
    }
}

/// An app's moving values. Keep one in the app's state; call [`Motion::tick`] on each frame message.
#[derive(Debug, Clone)]
pub struct Motion {
    anims: HashMap<String, Anim>,
    rest: HashMap<String, f32>,
    reduced: bool,
    now: Instant,
}

impl Default for Motion {
    fn default() -> Self {
        Motion::new()
    }
}

impl Motion {
    pub fn new() -> Motion {
        Motion { anims: HashMap::new(), rest: HashMap::new(), reduced: reduced(), now: Instant::now() }
    }

    /// Without motion whatever the setting says (CI's pictures: each page as it rests).
    pub fn still() -> Motion {
        Motion { reduced: true, ..Motion::new() }
    }

    /// Sends `key` to `target` over `ms` from wherever it is now (a value never set starts at `from`).
    pub fn go(&mut self, key: &str, from: f32, target: f32, ms: u64) {
        self.go_with(key, from, target, ms, Curve::Out);
    }

    /// As [`Motion::go`], on the spring (Liquid Glass): over [`SPRING`] ms, with a slight overshoot. Reduce motion: at once.
    pub fn spring_to(&mut self, key: &str, from: f32, target: f32) {
        self.go_with(key, from, target, SPRING, Curve::Spring);
    }

    fn go_with(&mut self, key: &str, from: f32, target: f32, ms: u64, curve: Curve) {
        let now = Instant::now();
        let cur = self.value_at(key, from, now);
        if self.reduced || ms == 0 || (cur - target).abs() < 1e-4 {
            self.anims.remove(key);
            self.rest.insert(key.to_string(), target);
            return;
        }
        self.anims.insert(key.to_string(), Anim { from: cur, to: target, start: now, dur: Duration::from_millis(ms), curve });
    }

    /// Starts `key` again from `from` to `target` (a page coming in each time it opens).
    pub fn restart(&mut self, key: &str, from: f32, target: f32, ms: u64) {
        self.anims.remove(key);
        self.rest.insert(key.to_string(), from);
        self.go(key, from, target, ms);
    }

    /// Sets `key` at once.
    pub fn set(&mut self, key: &str, v: f32) {
        self.anims.remove(key);
        self.rest.insert(key.to_string(), v);
    }

    fn value_at(&self, key: &str, default: f32, now: Instant) -> f32 {
        match self.anims.get(key) {
            Some(a) => a.at(now),
            None => self.rest.get(key).copied().unwrap_or(default),
        }
    }

    /// Where `key` is at the last frame (`default` if it was never set).
    pub fn get(&self, key: &str, default: f32) -> f32 {
        self.value_at(key, default, self.now)
    }

    /// Something is moving (frames are wanted).
    pub fn busy(&self) -> bool {
        !self.anims.is_empty()
    }

    /// Each frame: the new time, and what arrived rests where it arrived.
    pub fn tick(&mut self, now: Instant) {
        self.now = now;
        let done: Vec<String> = self.anims.iter().filter(|(_, a)| a.done(now)).map(|(k, _)| k.clone()).collect();
        for k in done {
            if let Some(a) = self.anims.remove(&k) {
                self.rest.insert(k, a.to);
            }
        }
    }

    /// Frames while something moves; nothing at rest.
    /// `on_frame` is a message's own name (Msg::Frame): iced needs one that holds nothing.
    pub fn subscription<M: 'static, F: Fn(Instant) -> M + Clone + Send + Sync + 'static>(&self, on_frame: F) -> Subscription<M> {
        if self.busy() {
            iced::window::frames().map(on_frame)
        } else {
            Subscription::none()
        }
    }
}

/// A page or panel coming up into place: `t` 0 (16 px lower) to 1 (where it sits).
pub fn rise<'a, M: 'a>(el: impl Into<Element<'a, M>>, t: f32) -> Element<'a, M> {
    let off = ((1.0 - t.clamp(0.0, 1.0)) * 16.0).round();
    container(el).padding(Padding { top: off, right: 0.0, bottom: 0.0, left: 0.0 }).width(Length::Fill).height(Length::Fill).into()
}

/// A list or drop-down opening: `t` of its full `height` shown, the rest clipped.
pub fn open<'a, M: 'a>(el: impl Into<Element<'a, M>>, t: f32, height: f32) -> Element<'a, M> {
    container(el).max_height((height * t.clamp(0.0, 1.0)).max(0.0)).clip(true).into()
}

/// `a` on its way to `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

/// A button that answers the pointer: `base` at rest, a little lighter under the pointer, a little darker while
/// pressed; `None` makes it look as it is and do nothing (never a dead control: a disabled one shows as such).
pub fn press<'a, M: Clone + 'a>(inner: impl Into<Element<'a, M>>, on: Option<M>, base: Color, radius: f32, line: Option<(Color, f32)>) -> Element<'a, M> {
    let enabled = on.is_some();
    button(inner)
        .padding(0)
        .on_press_maybe(on)
        .style(move |_: &Theme, st: button::Status| {
            let lift = |c: Color, k: f32| Color { a: if c.a < 0.05 { (k * 0.6).abs() } else { c.a }, ..mix(c, if k > 0.0 { Color::WHITE } else { Color::BLACK }, k.abs()) };
            let bg = match st {
                button::Status::Hovered if enabled => lift(base, 0.07),
                button::Status::Pressed if enabled => lift(base, -0.12),
                button::Status::Disabled => Color { a: base.a * 0.5, ..base },
                _ => base,
            };
            button::Style {
                background: if bg.a > 0.0 { Some(Background::Color(bg)) } else { None },
                text_color: Color::WHITE,
                border: Border { color: line.map(|l| l.0).unwrap_or(Color::TRANSPARENT), width: line.map(|l| l.1).unwrap_or(0.0), radius: radius.into() },
                ..button::Style::default()
            }
        })
        .into()
}

// ------------------------------------------------------------------ physical springs (Liquid Glass)
// Adapted from rust-glass (https://github.com/MasterKPG/rust-glass, crates/rust-glass/src/animation.rs), Copyright (c)
// 2026 Mohammad Amara, MIT License (src/glass/THIRD-PARTY.md). A value that follows its target like a damped spring,
// stepped with the exact solution of the oscillator, so it can be retargeted at any time without a jump and moves the
// same at any frame rate. The glass widgets (crate::glass) keep these in their own state and ask for frames only
// while one moves; Reduce motion sets them at once.

/// How a spring moves (SwiftUI's convention): `response`, the undamped period in seconds; `damping`, 1 arrives without
/// overshoot, lower bounces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    pub response: f32,
    pub damping: f32,
}

impl Tuning {
    pub const fn new(response: f32, damping: f32) -> Tuning {
        Tuning { response, damping }
    }
    /// Fast, no overshoot: colours and opacity.
    pub const SNAP: Tuning = Tuning::new(0.22, 1.0);
    /// Positions and sizes.
    pub const SMOOTH: Tuning = Tuning::new(0.38, 0.86);
    /// Lifts, presses and stretches.
    pub const PRESS: Tuning = Tuning::new(0.36, 0.62);
    /// A clear wobble: drops and menus.
    pub const BOUNCY: Tuning = Tuning::new(0.48, 0.68);
}

/// A value on a spring: where it is and how fast it moves (units per second).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    /// How close a step comes to the target before it stops.
    pub const PRECISION: f32 = 0.002;

    pub fn new(value: f32) -> Spring {
        Spring { value, velocity: 0.0 }
    }

    /// Moves towards `target` by `dt` seconds; true while it still moves.
    pub fn step(&mut self, target: f32, t: Tuning, dt: f32) -> bool {
        self.step_within(target, t, dt, Self::PRECISION)
    }

    /// As [`Spring::step`], stopping once the rest of the motion stays within `precision` (in the value's units).
    pub fn step_within(&mut self, target: f32, t: Tuning, dt: f32, precision: f32) -> bool {
        let w = std::f32::consts::TAU / t.response.max(0.01);
        let z = t.damping.clamp(0.05, 1.0);
        let x0 = self.value - target;
        let v0 = self.velocity;
        let dt = dt.clamp(0.0, 0.25);
        let (x, v, reach) = if z > 0.999 {
            let c = v0 + w * x0;
            let e = (-w * dt).exp();
            let (x, v) = ((x0 + c * dt) * e, (v0 - w * c * dt) * e);
            (x, v, x.abs() + (v + w * x).abs() / (std::f32::consts::E * w))
        } else {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            let b = (v0 + z * w * x0) / wd;
            let (x, v) = (e * (x0 * c + b * s), e * (v0 * c - (z * w * b + wd * x0) * s));
            (x, v, x.hypot((v + z * w * x) / wd))
        };
        self.value = target + x;
        self.velocity = v;
        if reach < precision {
            self.value = target;
            self.velocity = 0.0;
            return false;
        }
        true
    }

    /// Jumps to `value` and stops (Reduce motion).
    pub fn set(&mut self, value: f32) {
        *self = Spring::new(value);
    }
}

/// A pull past an end that gives less and less, never more than `limit` (rust-glass press.rs rubber_band).
pub fn rubber_band(distance: f32, limit: f32) -> f32 {
    let a = distance.abs() * 0.55;
    distance.signum() * (1.0 - 1.0 / (a / limit + 1.0)) * limit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spring_overshoots_a_little_and_settles() {
        assert_eq!(spring(0.0), 0.0);
        assert_eq!(spring(1.0), 1.0);
        let peak = (1..100).map(|i| spring(i as f32 / 100.0)).fold(0.0_f32, f32::max);
        assert!(peak > 1.01 && peak < 1.08, "a slight overshoot, not a bounce: {peak}");
        assert!((spring(0.97) - 1.0).abs() < 0.02, "settled before the end");
        // the same curve as Mantel's Theme.qml (springAt): halfway it's already past the middle
        assert!(spring(0.25) > 0.55);
    }

    #[test]
    fn values_travel_and_rest() {
        std::env::set_var("HEARTH_REDUCE_MOTION", "0");
        let mut m = Motion::new();
        assert!(!m.busy());
        m.go("dd", 0.0, 1.0, 180);
        assert!(m.busy(), "frames while it moves");
        let start = Instant::now();
        m.tick(start + Duration::from_millis(90));
        let mid = m.get("dd", 0.0);
        assert!(mid > 0.5 && mid < 1.0, "OutCubic is past half at half time: {mid}");
        m.tick(start + Duration::from_millis(400));
        assert_eq!(m.get("dd", 0.0), 1.0);
        assert!(!m.busy(), "nothing at rest");
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
    }

    #[test]
    fn reduce_motion_arrives_at_once() {
        let mut m = Motion::still();
        m.go("page", 0.0, 1.0, 260);
        assert!(!m.busy());
        assert_eq!(m.get("page", 0.0), 1.0);
    }
    #[test]
    fn physical_springs_settle_alike_at_any_frame_rate_and_stop() {
        let run = |dt: f32| {
            let mut s = Spring::new(0.0);
            let mut t = 0.0;
            while s.step(100.0, Tuning::SMOOTH, dt) {
                t += dt;
                assert!(t < 5.0, "never settles");
            }
            (s.value, t)
        };
        let (a, ta) = run(1.0 / 60.0);
        let (b, tb) = run(1.0 / 144.0);
        assert_eq!(a, 100.0);
        assert_eq!(b, 100.0);
        assert!((ta - tb).abs() < 0.1, "the same time at 60 and 144 frames: {ta} {tb}");
        // a halfway value is the same whatever the frame rate (exact solution)
        let mut x = Spring::new(0.0);
        let mut y = Spring::new(0.0);
        for _ in 0..6 { x.step(1.0, Tuning::BOUNCY, 0.05); }
        for _ in 0..30 { y.step(1.0, Tuning::BOUNCY, 0.01); }
        assert!((x.value - y.value).abs() < 1e-3);
        assert!(rubber_band(1e6, 12.0) <= 12.0 && rubber_band(-1e6, 12.0) >= -12.0);
    }
}
