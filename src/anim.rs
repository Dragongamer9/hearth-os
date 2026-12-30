//! Native-size live windows and fading snapshot ghosts. Client buffers are
//! never rescaled during transitions; resizing is left to the client.

use std::time::{Duration, Instant};

use smithay::{
    backend::{
        renderer::Texture as _,
        allocator::Fourcc,
        renderer::{
            Bind, Offscreen, Renderer,
            damage::OutputDamageTracker,
            element::{
                Id, Kind,
                memory::MemoryRenderBufferRenderElement,
                surface::WaylandSurfaceRenderElement,
                texture::TextureRenderElement,
                utils::{Relocate, RelocateRenderElement},
            },
            gles::{GlesRenderer, GlesTexture},
        },
    },
    desktop::Window,
    utils::{Logical, Physical, Point, Rectangle, Scale, Size, Transform},
};

use crate::{
    color::ColorElement,
    render::LumenElement,
    state::{Lumen, wstate},
};

smithay::backend::renderer::element::render_elements! {
    pub AnimInner<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Memory=MemoryRenderBufferRenderElement<GlesRenderer>,
    Color=ColorElement,
    Solid=smithay::backend::renderer::element::solid::SolidColorRenderElement,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, Logical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }
    fn restore(now: Instant) -> GeoAnim {
        GeoAnim { stationary: true, fade_only: false, from: rect(0.0, 0.0, 1200.0, 800.0),
            to: Some(rect(200.0, 100.0, 600.0, 400.0)), start: None,
            queued: now, old_size: (1200, 800).into(), duration: MAXIMIZE, curve: crate::ui::Curve::STANDARD }
    }
    #[test]
    fn live_windows_keep_native_size_before_and_after_every_client_commit() {
        let now = Instant::now();
        for stationary in [false, true] {
            let mut a = restore(now); a.stationary = stationary; a.start = Some(now);
            for millis in [0, 40, 140, 279, 450] {
                for actual in [a.from, a.to.unwrap(), rect(200.0, 100.0, 650.0, 420.0)] {
                    let shown = a.shown_at(actual, now + Duration::from_millis(millis), true);
                    assert_eq!(shown.size, actual.size, "client pixels must never stretch");
                    if stationary { assert_eq!(shown, actual); }
                }
            }
        }
    }
    #[test]
    fn resize_ghost_holds_briefly_until_a_new_buffer_arrives() {
        let now = Instant::now();
        let mut a = restore(now);
        let actual = a.from;
        assert_eq!(a.advance_at(actual, a.old_size, now + Duration::from_millis(30), true), Some(actual));
        assert!(a.start.is_none());
        let target = a.to.unwrap();
        let commit = now + Duration::from_millis(40);
        assert_eq!(a.advance_at(target, target.size.to_i32_round(), commit, true), Some(target));
        assert_eq!(a.start, Some(commit));
        assert_eq!(a.advance_at(target, target.size.to_i32_round(), commit + MAXIMIZE, true), None);
    }
    #[test]
    fn missing_or_constrained_client_buffers_have_a_bounded_wait_without_stretching() {
        let now = Instant::now();
        for actual in [rect(0.0, 0.0, 1200.0, 800.0), rect(200.0, 100.0, 650.0, 420.0)] {
            let mut a = restore(now);
            assert_eq!(a.advance_at(actual, actual.size.to_i32_round(), now + COMMIT_GRACE, true), Some(actual));
            assert!(a.start.is_some());
            assert_eq!(a.advance_at(actual, actual.size.to_i32_round(), now + COMMIT_GRACE + MAXIMIZE, true), None);
        }
    }
    #[test]
    fn a_late_client_cannot_extend_the_ghost_deadline() {
        let now = Instant::now();
        let mut a = restore(now);
        let late = now + COMMIT_GRACE + MAXIMIZE + Duration::from_millis(1);
        assert_eq!(a.advance_at(a.from, a.old_size, late, true), None);
        assert_eq!(a.start, Some(now + COMMIT_GRACE));
    }
    #[test]
    fn dragging_tracks_the_pointer_without_resizing_at_every_progress() {
        let now = Instant::now();
        for millis in [0, 40, 140, 279, 350] {
            let mut a = restore(now);
            let actual = a.to.unwrap();
            let at = now + Duration::from_millis(millis);
            let before = a.shown_at(actual, at, true);
            let delta = Point::from((80.0, -13.0));
            a.translate(delta);
            let after = a.shown_at(Rectangle::new(actual.loc + delta, actual.size), at, true);
            assert_eq!(after.loc, before.loc + delta);
            assert_eq!(before.size, after.size);
        }
    }
    #[test]
    fn restoring_only_fades_the_window_in_where_it_already_is() {
        let now = Instant::now();
        let frame = rect(200.0, 100.0, 600.0, 400.0);
        let a = GeoAnim { stationary: false, fade_only: true, from: frame, to: None, start: Some(now), queued: now,
            old_size: (600, 400).into(), duration: MINIMIZE, curve: crate::ui::Curve::STANDARD };
        for millis in [0, 45, 90, 135, 180] {
            assert_eq!(a.shown_at(frame, now + Duration::from_millis(millis), true), frame);
        }
        assert_eq!(a.opacity_at(now, true), 0.0);
        assert!((a.opacity_at(now + MINIMIZE, true) - 1.0).abs() < 0.001);
    }
    #[test]
    fn fading_in_never_moves_even_if_the_window_is_placed_elsewhere_mid_fade() {
        let now = Instant::now();
        let a = GeoAnim { stationary: false, fade_only: true, from: rect(200.0, 100.0, 600.0, 400.0), to: None,
            start: Some(now), queued: now, old_size: (600, 400).into(), duration: MINIMIZE, curve: crate::ui::Curve::STANDARD };
        let moved = rect(0.0, 0.0, 1920.0, 1080.0);
        for millis in [0, 45, 90, 135, 180] {
            assert_eq!(a.shown_at(moved, now + Duration::from_millis(millis), true), moved);
        }
    }
    #[test]
    fn fading_in_stays_hidden_until_a_resizing_client_is_ready() {
        let now = Instant::now();
        let frame = rect(0.0, 0.0, 1920.0, 1080.0);
        let mut a = GeoAnim { stationary: false, fade_only: true, from: frame, to: None, start: None, queued: now,
            old_size: (600, 400).into(), duration: MINIMIZE, curve: crate::ui::Curve::STANDARD };
        assert!(a.advance_at(frame, (600, 400).into(), now, true).is_some());
        assert_eq!(a.opacity_at(now, true), 0.0);
        a.advance_at(frame, (1920, 1080).into(), now + Duration::from_millis(10), true);
        assert_eq!(a.start, Some(now + Duration::from_millis(10)));
    }
    #[test]
    fn disabled_animations_finish_even_while_waiting() {
        let now = Instant::now();
        let mut a = restore(now);
        assert_eq!(a.advance_at(a.from, a.old_size, now, false), None);
        assert_eq!(a.shown_at(a.from, now, false), a.from);
    }
    #[test]
    fn resize_destinations_fade_in_without_stretching_even_if_the_ghost_is_offscreen() {
        let now = Instant::now();
        let mut a = restore(now);
        a.start = Some(now);
        let actual = a.to.unwrap();
        let start = a.opacity_at(now, true);
        let middle = a.opacity_at(now + MAXIMIZE / 2, true);
        let end = a.opacity_at(now + MAXIMIZE, true);
        assert!((start - 0.35).abs() < 0.001);
        assert!(start < middle && middle < end);
        assert!((end - 1.0).abs() < 0.001);
        assert_eq!(a.shown_at(actual, now + MAXIMIZE / 2, true).size, actual.size);
        assert_eq!(a.opacity_at(now, false), 1.0);
        a.start = None;
        assert!((a.opacity_at(now, true) - 0.35).abs() < 0.001);
    }

    #[test]
    fn equal_size_tile_moves_do_not_wait_for_a_resize_commit() {
        let client = Size::from((800, 562));
        assert!(!needs_resize(Rectangle::new((800, 0).into(), (800, 600).into()), client, 38));
        assert!(needs_resize(Rectangle::new((800, 0).into(), (801, 600).into()), client, 38));
    }
}

pub type AnimElement = RelocateRenderElement<AnimInner>;

pub const MAXIMIZE: Duration = Duration::from_millis(200);
const COMMIT_GRACE: Duration = Duration::from_millis(64);
pub const CLOSE: Duration = Duration::from_millis(180);
/// Finish promptly even when X11 clients are slow to repaint.
pub const MINIMIZE: Duration = Duration::from_millis(180);

/// Animates a live window's frame from `from` to wherever it is now.
#[derive(Debug, Clone, Copy)]
pub struct GeoAnim {
    /// Resize transitions reveal a newly drawn live window under a fading ghost.
    pub stationary: bool,
    /// Opening and restoring: only opacity changes, from fully transparent.
    pub fade_only: bool,
    pub from: Rectangle<f64, Logical>,
    /// Mode changes have a destination independent of the client's old buffer.
    pub to: Option<Rectangle<f64, Logical>>,
    /// `None` while waiting for the client to commit its new size.
    pub start: Option<Instant>,
    pub queued: Instant,
    /// Client size when the animation was queued, to notice the resize.
    pub old_size: Size<i32, Logical>,
    pub duration: Duration,
    pub curve: crate::ui::Curve,
}

impl GeoAnim {
    /// Where the window is drawn right now, given its real frame rect.
    pub fn shown(&self, actual: Rectangle<f64, Logical>) -> Rectangle<f64, Logical> {
        self.shown_at(actual, Instant::now(), crate::ui::animations())
    }

    fn progress(&self, now: Instant) -> f64 {
        self.start.map(|s| {
            if self.duration.is_zero() { 1.0 } else {
                (now.saturating_duration_since(s).as_secs_f64() / self.duration.as_secs_f64()).min(1.0)
            }
        }).unwrap_or(0.0)
    }

    fn shown_at(&self, actual: Rectangle<f64, Logical>, now: Instant, enabled: bool) -> Rectangle<f64, Logical> {
        if !enabled { return actual; }
        if self.stationary || self.fade_only { return actual; }
        let remaining = 1.0 - self.curve.at(self.progress(now));
        let delta = self.from.loc - actual.loc;
        Rectangle::new(actual.loc + Point::from((delta.x.clamp(-32.0, 32.0) * remaining,
            delta.y.clamp(-32.0, 32.0) * remaining)), actual.size)
    }

    pub fn opacity(&self) -> f32 {
        self.opacity_at(Instant::now(), crate::ui::animations())
    }

    fn opacity_at(&self, now: Instant, enabled: bool) -> f32 {
        if !enabled { return 1.0; }
        let reveal = self.curve.at(self.progress(now)) as f32;
        // A side snap can leave its old ghost mostly outside the output.
        // Reveal the destination too, so every resize has a visible transition
        // while the client keeps its native size and remains visible if slow.
        if self.stationary { 0.35 + 0.65 * reveal } else { reveal }
    }

    /// Translate both ends so pointer motion is never eased or delayed.
    pub fn translate(&mut self, delta: Point<f64, Logical>) {
        self.from.loc += delta;
        if let Some(to) = &mut self.to { to.loc += delta; }
    }

    /// Returns the displayed frame, or `None` when the live frame can take over.
    pub fn advance(&mut self, actual: Rectangle<f64, Logical>, current: Size<i32, Logical>) -> Option<Rectangle<f64, Logical>> {
        self.advance_at(actual, current, Instant::now(), crate::ui::animations())
    }

    fn advance_at(&mut self, actual: Rectangle<f64, Logical>, current: Size<i32, Logical>, now: Instant, enabled: bool) -> Option<Rectangle<f64, Logical>> {
        if !enabled { return None; }
        if self.start.is_none() && (current != self.old_size || now.saturating_duration_since(self.queued) >= COMMIT_GRACE) {
            self.start = Some(now.min(self.queued + COMMIT_GRACE));
        }
        if self.progress(now) < 1.0 { return Some(self.shown_at(actual, now, true)); }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GhostKind { Close, Minimize, Reconfigure }

/// A captured image of a window that has gone away, animating out.
pub struct Ghost {
    pub kind: GhostKind,
    /// Resize ghosts share the live window's clock, so a late client keeps its
    /// old image until fresh content arrives (with a bounded wait).
    pub follow: Option<Window>,
    pub id: Id,
    pub texture: GlesTexture,
    /// Frame rect (global logical) when captured.
    pub from: Rectangle<f64, Logical>,
    pub start: Instant,
    pub duration: Duration,
    pub workspace: usize,
    /// The window it was taken from, so a restore can pick up where it is.
    pub window_id: usize,
}

pub fn needs_resize(target: Rectangle<i32, Logical>, client: Size<i32, Logical>, titlebar: i32) -> bool {
    client != Size::from((target.size.w.max(1), (target.size.h - titlebar).max(1)))
}

/// `rect` shrunk about its centre by `f`.
pub fn to_inner(e: LumenElement) -> Option<AnimInner> {
    match e {
        LumenElement::Surface(s) => Some(AnimInner::Surface(s)),
        LumenElement::Memory(m) => Some(AnimInner::Memory(m)),
        LumenElement::Color(c) => Some(AnimInner::Color(c)),
        LumenElement::Solid(s) => Some(AnimInner::Solid(s)),
        _ => None,
    }
}

/// Relocates live elements without changing their pixel size or aspect ratio.
pub fn transform(
    elements: Vec<LumenElement>,
    actual: Rectangle<f64, Logical>,
    shown: Rectangle<f64, Logical>,
    scale: Scale<f64>,
) -> Vec<LumenElement> {
    debug_assert_eq!(actual.size, shown.size);
    let offset: Point<i32, Physical> = (shown.loc - actual.loc).to_physical(scale).to_i32_round();
    elements
        .into_iter()
        .filter_map(to_inner)
        .map(|inner| {
            LumenElement::Anim(RelocateRenderElement::from_element(
                inner,
                offset,
                Relocate::Relative,
            ))
        })
        .collect()
}

impl Ghost {
    pub fn progress(&self) -> f64 {
        let start = self.follow.as_ref().and_then(|w| wstate(w).anim.get())
            .map(|a| a.start.or_else(|| (a.queued.elapsed() >= COMMIT_GRACE).then_some(a.queued + COMMIT_GRACE)))
            .unwrap_or(Some(self.start));
        start.map_or(0.0, |start| crate::ui::anim_t(start, self.duration))
    }

    pub fn done(&self) -> bool {
        self.progress() >= 1.0
    }

    /// Output-relative element for this ghost, or `None` once finished.
    pub fn element(&self, renderer: &mut GlesRenderer, origin: Point<i32, Logical>, scale: Scale<f64>) -> Option<LumenElement> {
        let t = self.progress();
        if t >= 1.0 {
            return None;
        }
        let (rect, alpha) = match self.kind {
            // Minimizing fades out in place, with no motion.
            GhostKind::Minimize => (self.from, (1.0 - crate::ui::Curve::STANDARD.at(t)) as f32),
            GhostKind::Close => {
                let e = crate::ui::Curve::ACCELERATE.at(t);
                (Rectangle::new(self.from.loc + Point::from((0.0, 8.0 * e)), self.from.size), (1.0 - e) as f32)
            }
            GhostKind::Reconfigure => (self.from, ((1.0 - crate::ui::Curve::STANDARD.at(t)) * 0.55) as f32),
        };
        let loc = (rect.loc - origin.to_f64()).to_physical(scale);
        let px = self.texture.size();
        Some(LumenElement::Texture(TextureRenderElement::from_static_texture(
            self.id.clone(),
            renderer.context_id(),
            loc,
            self.texture.clone(),
            1,
            Transform::Normal,
            Some(alpha),
            Some(Rectangle::from_size((px.w as f64, px.h as f64).into())),
            Some(rect.size.to_i32_round()),
            None,
            Kind::Unspecified,
        )))
    }
}

impl Lumen {
    /// Renders `window` (with its title bar) into a texture, for ghost animations.
    pub fn snapshot_window(&mut self, window: &Window) -> Option<(GlesTexture, Rectangle<f64, Logical>)> {
        if !crate::ui::animations() {
            return None;
        }
        let frame = self.frame_rect(window)?;
        let output = self.output_for_window(window)?;
        let scale = Scale::from(output.current_scale().fractional_scale());
        let phys: Size<i32, Physical> = frame.size.to_f64().to_physical(scale).to_i32_round();
        if phys.w <= 0 || phys.h <= 0 {
            return None;
        }
        let loc = self.workspaces[self.workspace_of(window)?].element_location(window)?;
        let render_loc = (loc - window.geometry().loc - frame.loc).to_f64().to_physical(scale).to_i32_round();
        let title = crate::handlers::xdg::window_title(window);
        let app_id = crate::handlers::xdg::window_app_id(window);
        let st = wstate(window);
        let ssd = st.ssd.get();
        let maximized = st.mode.get() != crate::state::WindowMode::Floating;
        let focused = self.focused_window().as_ref() == Some(window);

        let renderer = self.backend.renderer();
        let mut elements: Vec<LumenElement> = Vec::new();
        if ssd {
            let bar = Rectangle::new((0, 0).into(), (frame.size.w, crate::shell::TITLEBAR).into());
            if let Some(e) = self
                .ui
                .titlebar_element(renderer, window.id(), &title, &app_id, bar, focused, maximized, scale.x, 1.0)
            {
                elements.push(e);
            }
        }
        let bar_h = if ssd { crate::shell::TITLEBAR } else { 0 };
        let content = Rectangle::new(
            Point::<i32, Logical>::from((0, bar_h)).to_f64().to_physical(scale).to_i32_round(),
            window.geometry().size.to_f64().to_physical(scale).to_i32_round(),
        );
        let clip = crate::render::window_clip(window, content, self.theme.radius, scale, phys.h);
        crate::render::window_elements(renderer, window, render_loc, scale, 1.0, None, clip, &mut elements);
        let buffer_size = phys.to_logical(1).to_buffer(1, Transform::Normal);
        let mut texture: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, buffer_size).ok()?;
        {
            let mut fb = renderer.bind(&mut texture).ok()?;
            let mut tracker = OutputDamageTracker::new(phys, scale, Transform::Normal);
            tracker
                .render_output(renderer, &mut fb, 0, &elements, [0.0, 0.0, 0.0, 0.0])
                .ok()?;
        }
        Some((texture, frame.to_f64()))
    }

    pub fn push_ghost(&mut self, window: &Window, kind: GhostKind, duration: Duration) {
        let captured = self
            .pending_close
            .iter()
            .position(|(id, _, _, t)| *id == window.id() && t.elapsed() < Duration::from_secs(6))
            .map(|i| self.pending_close.remove(i))
            .map(|(_, tex, rect, _)| (tex, rect))
            .or_else(|| self.snapshot_window(window));
        if let Some((texture, from)) = captured {
            self.ghosts.push(Ghost {
                kind,
                follow: None,
                id: Id::new(),
                texture,
                from,
                start: Instant::now(),
                duration,
                workspace: self.workspace_of(window).unwrap_or(self.active_ws),
                window_id: window.id(),
            });
        }
        self.queue_redraw_all();
    }

    /// Starts a geometry animation from `from` (global logical frame rect).
    /// With `wait`, the clock starts when the client has drawn at its new size.
    pub fn animate_from(&mut self, window: &Window, from: Rectangle<f64, Logical>, duration: Duration, curve: crate::ui::Curve, wait: bool) {
        if !crate::ui::animations() {
            wstate(window).anim.set(None);
            return;
        }
        let now = Instant::now();
        wstate(window).anim.set(Some(GeoAnim {
            stationary: false,
            fade_only: false,
            from,
            to: None,
            start: (!wait).then_some(now),
            queued: now,
            old_size: window.geometry().size,
            duration,
            curve,
        }));
        self.queue_redraw_all();
    }

    /// Fades a window in where it is, with no motion. Opening and restoring share this.
    /// `wait` keeps it hidden until a client resizing to its first size has drawn it.
    pub fn fade_in_window(&mut self, window: &Window, wait: bool) {
        let Some(frame) = self.frame_rect(window) else { return };
        self.animate_from(window, frame.to_f64(), MINIMIZE, crate::ui::Curve::STANDARD, wait);
        let st = wstate(window);
        if let Some(mut anim) = st.anim.get() {
            anim.fade_only = true;
            st.anim.set(Some(anim));
        }
    }

}
