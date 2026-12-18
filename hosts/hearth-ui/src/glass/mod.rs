//! Liquid Glass inside every Hearth Rust app (the owner, Dec 18, 2026: port rust-glass's look into the shared code so
//! every app gets it): glass that bends what's under it at its edges, with colour dispersion, a rim of light, a
//! shadow tinted by the light through it, shapes that fuse like drops, and everything on springs.
//!
//! Adapted from rust-glass (https://github.com/MasterKPG/rust-glass) by Mohammad Amara, MIT License: the shader
//! (glass.wgsl), the materials and corners ([`engine`]), the springs (crate::motion::Spring) and the widgets' motion
//! ([`widgets`]). See THIRD-PARTY.md in this folder.
//!
//! When it's used ([`active`]):
//! * Settings › Personalization › Glass is on (desktop.json glassMaterial, else the Glass look or the Liquid Glass
//!   layout), and the glass isn't solid right now (Panel transparency Solid, Reduce see-through, or Solid glass on
//!   battery while on battery). Off or solid: everything is drawn exactly as before.
//! * The app draws with the graphics card (wgpu) and the glass's shader was accepted. With the CPU (tiny-skia) or a
//!   graphics card that refuses it: today's glass.
//! * A weak graphics card (a software one, a virtual one, or OpenGL) gets the light path: no colour dispersion, no
//!   light-tinted shadow, one look-up a pixel. HEARTH_GLASS_QUALITY=full|light overrides (CI's pictures).
//! * Blur (glassBlur) softens what the glass bends; See through (glassClear) sets how much of the look's colour is in
//!   it; Tint the glass with your accent (glassTint); Reduce motion: springs arrive at once.
//! * On Firebox with see-through windows, what's behind the window is blurred by Firebox, as before; this glass
//!   bends the app's own content under it and lights its edges.
//!
//! Light at rest (red flag 19): the glass is drawn only when iced draws; the widgets ask for frames only while a
//! spring moves.

pub mod engine;
pub mod widgets;

pub use engine::{Back, Corner, Glass, Material, Shape};
pub use widgets::{drops, panel, picture, slider, tabs, DropItem};

use crate::theme::Pal;
use iced::{Color, Point};
use serde_json::{Map, Value};
use std::sync::RwLock;

/// The person's Glass settings as they are now (read with the look: theme::load).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Glass, the material, is on.
    pub on: bool,
    /// The glass is solid right now (Panel transparency Solid, Reduce see-through, Solid glass on battery).
    pub solid: bool,
    /// Blur 0 (clear) .. 1 (frosted).
    pub blur: f32,
    /// See through 0 (frosted) .. 1 (clear).
    pub clear: f32,
    /// Tint the glass with your accent.
    pub tint: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look { on: false, solid: false, blur: 0.25, clear: 0.5, tint: false }
    }
}

static LOOK: RwLock<Option<Look>> = RwLock::new(None);

/// The Glass settings from desktop.json (`on_battery`: whether the PC runs on its battery now).
pub fn look_from(d: &Map<String, Value>, on_battery: bool) -> Look {
    let s = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("");
    let b = |k: &str| d.get(k).and_then(Value::as_bool) == Some(true);
    let n = |k: &str, def: f64| d.get(k).and_then(Value::as_f64).unwrap_or(def).clamp(0.0, 100.0) as f32 / 100.0;
    Look {
        on: crate::theme::glass_on(s("glassMaterial"), s("look"), s("barLayout")),
        solid: s("panelGlass") == "solid" || b("reduceSeeThrough") || (b("glassBattery") && on_battery),
        blur: n("glassBlur", 25.0),
        clear: n("glassClear", 50.0),
        tint: b("glassTint"),
    }
}

/// Read again (theme::load calls this whenever the look is loaded: at start and when desktop.json changes).
pub fn refresh(d: &Map<String, Value>) {
    let l = look_from(d, crate::theme::on_battery());
    crate::motion::set_reduced_cached(d.get("reduceMotion").and_then(Value::as_bool) == Some(true));
    if let Ok(mut w) = LOOK.write() {
        *w = Some(l);
    }
}

pub fn look() -> Look {
    if let Some(l) = LOOK.read().ok().and_then(|g| *g) {
        return l;
    }
    let d = std::fs::read(crate::theme::desktop_json()).ok().and_then(|b| serde_json::from_slice::<Map<String, Value>>(&b).ok()).unwrap_or_default();
    refresh(&d);
    look_from(&d, crate::theme::on_battery())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Full,
    Light,
}

/// The decision, from its parts (tested): settings, whether wgpu draws, the shader's fate, the graphics card's kind.
pub fn decide(l: Look, wgpu: bool, broken: bool, adapter: Option<(&str, &str)>, forced: Option<&str>) -> Option<Quality> {
    if forced == Some("off") || !l.on || l.solid || !wgpu || broken {
        return None;
    }
    match forced {
        Some("full") => return Some(Quality::Full),
        Some("light") => return Some(Quality::Light),
        _ => {}
    }
    match adapter {
        Some((kind, backend)) if kind.contains("Cpu") || kind.contains("Virtual") || backend.contains("Gl") => Some(Quality::Light),
        _ => Some(Quality::Full),
    }
}

/// The glass is drawn on the graphics card now (Some), and how; None: today's glass (or none, with Glass off).
pub fn active() -> Option<Quality> {
    let forced = std::env::var("HEARTH_GLASS_QUALITY").ok();
    let wgpu = crate::app::gpu_started();
    let adapter = crate::app::adapter();
    decide(look(), wgpu, engine::broken(), adapter.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), forced.as_deref())
}

/// The window's background the glass sits on (top and bottom) and its soft light: the look's own colours, so the
/// glass's edges bend and catch what's really there.
pub fn backdrop(p: &Pal) -> (Color, Color) {
    (p.bg, p.bg2)
}

/// The glass's body: the look's panel colour (or the accent with Tint the glass), as strong as See through says,
/// never less than today's readable glass on a see-through window.
pub fn body(p: &Pal, l: &Look) -> (Color, f32) {
    let c = if l.tint { Pal::mix(p.panel, p.accent, 0.35) } else { p.panel };
    let k = 0.92 - 0.5 * l.clear;
    let k = match p.glass_alpha() {
        Some(_) => p.glass_surface(c, p.text).a.max(k * 0.8),
        None => k,
    };
    (Pal::a(c, 1.0), k.clamp(0.3, 0.95))
}

/// How much the glass blurs what it bends (points), from Blur.
pub fn blur_points(l: &Look, base: f32) -> f32 {
    base * (0.35 + 1.6 * l.blur)
}

/// A glass ready to fill in for `p`'s look and the settings now.
pub fn base(p: &Pal, shapes: Vec<Shape>, m: Material, q: Quality) -> Glass {
    let l = look();
    let mut m = m;
    m.blur = blur_points(&l, m.blur);
    let mut g = Glass::new(shapes, m, backdrop(p), p.dark);
    g.light_path = q == Quality::Light;
    g.body_alpha = p.glass_alpha().map(|a| (a + 0.15).min(1.0)).unwrap_or(1.0);
    g.ambient = Some((Point::new(-40.0, -60.0), 420.0, if p.dark { 0.10 } else { 0.06 }, p.accent));
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> Map<String, Value> {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn glass_follows_the_settings() {
        let on = look_from(&m(r#"{"glassMaterial": "on", "glassBlur": 80, "glassClear": 20, "glassTint": true}"#), false);
        assert!(on.on && !on.solid && on.tint);
        assert!((on.blur - 0.8).abs() < 1e-6 && (on.clear - 0.2).abs() < 1e-6);
        assert_eq!(decide(on, true, false, None, None), Some(Quality::Full));
        // Glass off: today's look exactly (no glass drawn)
        let off = look_from(&m(r#"{"look": "glass", "glassMaterial": "off"}"#), false);
        assert_eq!(decide(off, true, false, None, None), None);
        // the Glass look turns it on by itself, as Mantel's Theme.glassOn
        assert!(look_from(&m(r#"{"look": "glass"}"#), false).on);
        // solid: Panel transparency Solid, Reduce see-through, Solid glass on battery (only while on battery)
        for s in [r#"{"glassMaterial": "on", "panelGlass": "solid"}"#, r#"{"glassMaterial": "on", "reduceSeeThrough": true}"#] {
            assert_eq!(decide(look_from(&m(s), false), true, false, None, None), None, "{s}");
        }
        let batt = m(r#"{"glassMaterial": "on", "glassBattery": true}"#);
        assert_eq!(decide(look_from(&batt, true), true, false, None, None), None, "on battery: solid");
        assert!(decide(look_from(&batt, false), true, false, None, None).is_some(), "plugged in: glass");
        // Blur and See through change what's drawn
        let a = look_from(&m(r#"{"glassMaterial": "on", "glassBlur": 0}"#), false);
        let b = look_from(&m(r#"{"glassMaterial": "on", "glassBlur": 100}"#), false);
        assert!(blur_points(&a, 10.0) < blur_points(&b, 10.0));
        let p = crate::theme::load();
        let clear = look_from(&m(r#"{"glassMaterial": "on", "glassClear": 100}"#), false);
        let frost = look_from(&m(r#"{"glassMaterial": "on", "glassClear": 0}"#), false);
        assert!(body(&p, &clear).1 < body(&p, &frost).1, "clearer glass has less of the look's colour");
    }

    #[test]
    fn no_graphics_card_or_a_refused_shader_keeps_todays_glass() {
        let on = look_from(&m(r#"{"glassMaterial": "on"}"#), false);
        assert_eq!(decide(on, false, false, None, None), None, "tiny-skia (the CPU): today's glass");
        assert_eq!(decide(on, true, true, None, None), None, "the shader was refused: today's glass");
        assert_eq!(decide(on, true, false, None, Some("off")), None);
    }

    #[test]
    fn weak_graphics_cards_get_the_light_path() {
        let on = look_from(&m(r#"{"glassMaterial": "on"}"#), false);
        assert_eq!(decide(on, true, false, Some(("Cpu", "Vulkan")), None), Some(Quality::Light), "llvmpipe / lavapipe");
        assert_eq!(decide(on, true, false, Some(("IntegratedGpu", "Gl")), None), Some(Quality::Light), "OpenGL");
        assert_eq!(decide(on, true, false, Some(("DiscreteGpu", "Vulkan")), None), Some(Quality::Full));
        assert_eq!(decide(on, true, false, Some(("IntegratedGpu", "Vulkan")), None), Some(Quality::Full), "a handheld's own GPU");
        assert_eq!(decide(on, true, false, Some(("Cpu", "Vulkan")), Some("full")), Some(Quality::Full));
    }
}
