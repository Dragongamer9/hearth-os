//! A window's real output scale. The core protocol only has whole-number
//! scales, which at 150% means drawing at 2× and being shrunk by the compositor;
//! wp_fractional_scale_v1 with wp_viewporter lets us draw 1:1 with the panel.

use smithay_client_toolkit::{
    dispatch2::Dispatch2,
    reexports::{
        client::{Connection, Dispatch, QueueHandle, globals::GlobalList, protocol::wl_surface::WlSurface},
        protocols::wp::{
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                wp_fractional_scale_v1::{self, WpFractionalScaleV1},
            },
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
    },
};

use crate::NoEvents;

/// Told when the compositor picks a surface's scale.
pub trait FractionalScaleHandler: Sized {
    fn preferred_scale(&mut self, qh: &QueueHandle<Self>, factor: f64);
}

/// User data for the wp_fractional_scale_v1 object.
pub struct FractionalScaleData;

impl<S: FractionalScaleHandler> Dispatch2<WpFractionalScaleV1, S> for FractionalScaleData {
    fn event(
        &self,
        state: &mut S,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        qh: &QueueHandle<S>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.preferred_scale(qh, scale as f64 / 120.0);
        }
    }
}

/// How a window's surface maps to device pixels.
pub struct SurfaceScale {
    integer: i32,
    preferred: Option<f64>,
    viewport: Option<WpViewport>,
    _fractional: Option<WpFractionalScaleV1>,
}

impl SurfaceScale {
    /// Call before the surface's first commit.
    pub fn bind<S>(globals: &GlobalList, surface: &WlSurface, qh: &QueueHandle<S>) -> SurfaceScale
    where
        S: Dispatch<WpViewporter, NoEvents>
            + Dispatch<WpViewport, NoEvents>
            + Dispatch<WpFractionalScaleManagerV1, NoEvents>
            + Dispatch<WpFractionalScaleV1, FractionalScaleData>
            + 'static,
    {
        let viewport = globals
            .bind::<WpViewporter, S, NoEvents>(qh, 1..=1, NoEvents)
            .ok()
            .map(|viewporter| viewporter.get_viewport(surface, qh, NoEvents));
        let fractional = viewport.as_ref().and_then(|_| {
            let manager = globals.bind::<WpFractionalScaleManagerV1, S, NoEvents>(qh, 1..=1, NoEvents).ok()?;
            Some(manager.get_fractional_scale(surface, qh, FractionalScaleData))
        });
        SurfaceScale { integer: 1, preferred: None, viewport, _fractional: fractional }
    }

    /// The scale to draw at.
    pub fn factor(&self) -> f64 {
        self.preferred.unwrap_or(self.integer.max(1) as f64)
    }

    /// The surface's viewport, of which a surface may only have one.
    pub fn viewport(&self) -> Option<&WpViewport> {
        self.viewport.as_ref()
    }

    /// Records wl_surface's whole-number scale; true if the drawing scale changed.
    pub fn set_integer(&mut self, factor: i32) -> bool {
        let before = self.factor();
        self.integer = factor;
        self.factor() != before
    }

    /// Records the fractional scale; true if the drawing scale changed.
    pub fn set_preferred(&mut self, factor: f64) -> bool {
        let before = self.factor();
        self.preferred = Some(factor);
        self.factor() != before
    }

    /// The buffer size for a window of `width`×`height` logical pixels.
    pub fn pixels(&self, width: u32, height: u32) -> (i32, i32) {
        let factor = self.factor();
        ((width as f64 * factor).round().max(1.0) as i32, (height as f64 * factor).round().max(1.0) as i32)
    }

    /// Tells the compositor how the next buffer maps onto the window.
    pub fn apply(&self, surface: &WlSurface, width: u32, height: u32) {
        surface.set_buffer_scale(if self.preferred.is_some() { 1 } else { self.integer.max(1) });
        if let Some(viewport) = &self.viewport {
            viewport.set_destination(width as i32, height as i32);
        }
    }
}
