//! Colour pipeline for HDR outputs.
//!
//! In HDR mode the scene is composited into an FP16 buffer in "extended sRGB":
//! BT.709 primaries, sRGB transfer, 1.0 = SDR reference white, values above 1.0
//! (and below 0.0 for wide gamut) allowed. A final pass converts that to
//! BT.2020 + PQ for the display. Surfaces that declare themselves as PQ via the
//! colour-management protocol are decoded into the same space while they are
//! drawn, so SDR and HDR content blend consistently.

use smithay::{
    backend::renderer::{
        Frame,
        element::{Element, Id, Kind, RenderElement, UnderlyingStorage, surface::WaylandSurfaceRenderElement},
        gles::{GlesError, GlesFrame, GlesRenderer, GlesTexProgram, Uniform, UniformName, UniformType},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Rectangle, Scale, Transform},
};

use crate::{render::LumenElement, state::OutputState};

pub use crate::color_protocol::ColorManagementState;

/// HDR parameters of an output with HDR enabled.
#[derive(Debug, Clone)]
pub struct OutputColor {
    pub sdr_white: f32,
    pub peak: f32,
    pub decode_pq: Option<GlesTexProgram>,
}

impl OutputColor {
    pub fn for_output(state: &OutputState) -> Option<OutputColor> {
        if !state.hdr_enabled.get() {
            return None;
        }
        Some(OutputColor {
            sdr_white: state.sdr_white_nits.get(),
            peak: state.peak_nits.get(),
            decode_pq: state.programs.borrow().as_ref().map(|p| p.decode_pq.clone()),
        })
    }
}

/// Rounded corners for a window: everything outside `rect` (render-target
/// physical pixels, y down) is cut away, with per-corner radii.
#[derive(Debug, Clone, Copy)]
pub struct Clip {
    pub rect: Rectangle<f64, Physical>,
    /// Top-left, top-right, bottom-right, bottom-left.
    pub radii: [f32; 4],
    /// Height of the render target, to turn `gl_FragCoord` into y-down pixels.
    pub target_h: f32,
}

thread_local! {
    static ROUNDED: std::cell::RefCell<Option<GlesTexProgram>> = const { std::cell::RefCell::new(None) };
}

fn rounded_program(renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
    ROUNDED.with_borrow_mut(|p| {
        if p.is_none() {
            match renderer.compile_custom_texture_shader(format!("{PREAMBLE}{ROUNDED_TEX}"), &clip_uniforms()) {
                Ok(program) => *p = Some(program),
                Err(err) => tracing::warn!(?err, "rounded-corner shader failed; windows stay square"),
            }
        }
        p.clone()
    })
}

fn clip_uniforms() -> Vec<UniformName<'static>> {
    vec![
        UniformName::new("clip_rect", UniformType::_4f),
        UniformName::new("clip_radii", UniformType::_4f),
        UniformName::new("clip_target_h", UniformType::_1f),
        UniformName::new("clip_flip", UniformType::_1f),
    ]
}

/// Wraps a surface element so it is decoded correctly for the output and,
/// with `clip`, gets rounded corners.
pub fn wrap_surface(
    renderer: &mut GlesRenderer,
    element: WaylandSurfaceRenderElement<GlesRenderer>,
    scale: Scale<f64>,
    hdr: Option<&OutputColor>,
    clip: Option<Clip>,
) -> LumenElement {
    let pq = hdr.and_then(|hdr| {
        let tf = crate::color_protocol::transfer_for_element(element.id());
        matches!(tf, crate::color_protocol::Transfer::Pq)
            .then(|| hdr.decode_pq.clone().map(|p| (p, hdr.sdr_white)))
            .flatten()
    });
    // Only elements that reach into a rounded corner need the shader.
    let clip = clip.filter(|c| {
        let g = element.geometry(scale).to_f64();
        let r = c.radii.iter().cloned().fold(0.0, f32::max) as f64;
        let (top, bottom) = (c.rect.loc.y + r, c.rect.loc.y + c.rect.size.h - r);
        let (left, right) = (c.rect.loc.x + r, c.rect.loc.x + c.rect.size.w - r);
        (g.loc.y < top || g.loc.y + g.size.h > bottom) && (g.loc.x < left || g.loc.x + g.size.w > right)
    });
    let (program, uniforms) = match (pq, clip) {
        (Some((program, white)), _) => (program, vec![Uniform::new("sdr_white", white)]),
        (None, Some(_)) => match rounded_program(renderer) {
            Some(program) => (program, Vec::new()),
            None => return LumenElement::Surface(element),
        },
        (None, None) => return LumenElement::Surface(element),
    };
    let natural = element.geometry(scale);
    LumenElement::Color(ColorElement {
        inner: element,
        program,
        uniforms,
        clip: clip.map(|c| (c, natural)),
    })
}

const PREAMBLE: &str = r#"#version 100
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

// Rounded-rectangle clip, in y-down render-target pixels.
uniform vec4 clip_rect;
uniform vec4 clip_radii;
uniform float clip_target_h;
uniform float clip_flip;

float clip_coverage() {
    vec2 p = vec2(gl_FragCoord.x, clip_flip > 0.5 ? clip_target_h - gl_FragCoord.y : gl_FragCoord.y);
    vec2 half_size = clip_rect.zw * 0.5;
    vec2 rel = p - clip_rect.xy - half_size;
    float r = rel.x < 0.0 ? (rel.y < 0.0 ? clip_radii.x : clip_radii.w) : (rel.y < 0.0 ? clip_radii.y : clip_radii.z);
    vec2 q = abs(rel) - half_size + r;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
    // In a rounded corner, end the content a device pixel inside the arc so
    // its antialiased edge sits under the frame outline instead of outside it.
    float inset = (r > 0.0 && q.x > 0.0 && q.y > 0.0) ? 1.0 : 0.0;
    return clamp(0.5 - d - inset, 0.0, 1.0);
}

const float PQ_M1 = 0.1593017578125;
const float PQ_M2 = 78.84375;
const float PQ_C1 = 0.8359375;
const float PQ_C2 = 18.8515625;
const float PQ_C3 = 18.6875;

vec3 pq_to_nits(vec3 e) {
    vec3 ep = pow(clamp(e, 0.0, 1.0), vec3(1.0 / PQ_M2));
    vec3 num = max(ep - PQ_C1, 0.0);
    vec3 den = PQ_C2 - PQ_C3 * ep;
    return 10000.0 * pow(num / den, vec3(1.0 / PQ_M1));
}

vec3 nits_to_pq(vec3 nits) {
    vec3 y = pow(clamp(nits / 10000.0, 0.0, 1.0), vec3(PQ_M1));
    return pow((PQ_C1 + PQ_C2 * y) / (1.0 + PQ_C3 * y), vec3(PQ_M2));
}

// Sign-preserving ("extended") sRGB transfer functions.
float srgb_eotf1(float v) {
    float a = abs(v);
    float l = a <= 0.04045 ? a / 12.92 : pow((a + 0.055) / 1.055, 2.4);
    return sign(v) * l;
}
float srgb_oetf1(float v) {
    float a = abs(v);
    float e = a <= 0.0031308 ? a * 12.92 : 1.055 * pow(a, 1.0 / 2.4) - 0.055;
    return sign(v) * e;
}
vec3 srgb_eotf(vec3 v) { return vec3(srgb_eotf1(v.r), srgb_eotf1(v.g), srgb_eotf1(v.b)); }
vec3 srgb_oetf(vec3 v) { return vec3(srgb_oetf1(v.r), srgb_oetf1(v.g), srgb_oetf1(v.b)); }

// Column-major matrices between linear BT.709 and BT.2020.
const mat3 BT709_TO_BT2020 = mat3(
    0.6274040, 0.0690970, 0.0163916,
    0.3292820, 0.9195400, 0.0880132,
    0.0433136, 0.0113612, 0.8955950);
const mat3 BT2020_TO_BT709 = mat3(
    1.6604910, -0.1245505, -0.0181508,
    -0.5876411, 1.1328999, -0.1005789,
    -0.0728499, -0.0083494, 1.1187297);
"#;

/// Decodes a PQ/BT.2020 client buffer into the extended-sRGB scene space.
const DECODE_PQ: &str = r#"
uniform float sdr_white;
void main() {
    vec4 c = texture2D(tex, v_coords);
    vec3 rgb = c.a > 0.0 ? c.rgb / c.a : vec3(0.0);
    vec3 linear709 = BT2020_TO_BT709 * (pq_to_nits(rgb) / sdr_white);
    vec3 scene = srgb_oetf(linear709);
#if defined(NO_ALPHA)
    gl_FragColor = vec4(scene, 1.0) * alpha * clip_coverage();
#else
    gl_FragColor = vec4(scene * c.a, c.a) * alpha * clip_coverage();
#endif
}
"#;

/// A plain texture draw with rounded corners.
const ROUNDED_TEX: &str = r#"
void main() {
    vec4 c = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    c = vec4(c.rgb, 1.0);
#endif
    gl_FragColor = c * alpha * clip_coverage();
}
"#;

/// Encodes the extended-sRGB scene to BT.2020/PQ for the display.
const ENCODE_PQ: &str = r#"
uniform float sdr_white;
uniform float peak;
void main() {
    vec4 c = texture2D(tex, v_coords);
    vec3 linear709 = srgb_eotf(c.rgb);
    vec3 nits = max(BT709_TO_BT2020 * linear709, 0.0) * sdr_white;
    // Soft roll-off towards the panel's peak instead of hard clipping.
    float knee = peak * 0.75;
    vec3 over = max(nits - knee, 0.0);
    vec3 range = vec3(peak - knee);
    nits = min(nits, knee) + range * (over / (over + range));
    gl_FragColor = vec4(nits_to_pq(nits), 1.0);
}
"#;

#[derive(Debug, Clone)]
pub struct Programs {
    pub decode_pq: GlesTexProgram,
    pub encode_pq: GlesTexProgram,
}

impl Programs {
    pub fn compile(renderer: &mut GlesRenderer) -> Result<Programs, GlesError> {
        let decode_pq = renderer.compile_custom_texture_shader(
            format!("{PREAMBLE}{DECODE_PQ}"),
            &[vec![UniformName::new("sdr_white", UniformType::_1f)], clip_uniforms()].concat(),
        )?;
        let encode_pq = renderer.compile_custom_texture_shader(
            format!("{PREAMBLE}{ENCODE_PQ}"),
            &[
                UniformName::new("sdr_white", UniformType::_1f),
                UniformName::new("peak", UniformType::_1f),
            ],
        )?;
        Ok(Programs { decode_pq, encode_pq })
    }
}

/// A surface drawn with a colour-conversion shader.
#[derive(Debug)]
pub struct ColorElement {
    inner: WaylandSurfaceRenderElement<GlesRenderer>,
    program: GlesTexProgram,
    uniforms: Vec<Uniform<'static>>,
    /// The clip, and the element geometry it was expressed against (so it
    /// follows the element when an animation rescales it).
    clip: Option<(Clip, Rectangle<i32, Physical>)>,
}

impl Element for ColorElement {
    fn id(&self) -> &Id {
        self.inner.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }
    fn transform(&self) -> smithay::utils::Transform {
        self.inner.transform()
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if self.clip.is_some() {
            // The cut-away corners show what is behind.
            return OpaqueRegions::default();
        }
        self.inner.opaque_regions(scale)
    }
    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }
    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for ColorElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&smithay::utils::user_data::UserDataMap>,
    ) -> Result<(), GlesError> {
        let mut uniforms = self.uniforms.clone();
        let (rect, radii, target_h) = match self.clip {
            Some((c, natural)) => {
                let sx = dst.size.w as f64 / natural.size.w.max(1) as f64;
                let sy = dst.size.h as f64 / natural.size.h.max(1) as f64;
                let rect = [
                    (dst.loc.x as f64 + (c.rect.loc.x - natural.loc.x as f64) * sx) as f32,
                    (dst.loc.y as f64 + (c.rect.loc.y - natural.loc.y as f64) * sy) as f32,
                    (c.rect.size.w * sx) as f32,
                    (c.rect.size.h * sy) as f32,
                ];
                let k = sx.min(sy) as f32;
                (rect, c.radii.map(|r| r * k), c.target_h)
            }
            None => ([-1.0e6, -1.0e6, 2.0e6, 2.0e6], [0.0; 4], 0.0),
        };
        uniforms.push(Uniform::new("clip_rect", rect));
        uniforms.push(Uniform::new("clip_radii", radii));
        uniforms.push(Uniform::new("clip_target_h", target_h));
        // Smithay draws upside down into GL's bottom-up framebuffers, except
        // when the target transform already flips (EGL window surfaces).
        let flip = if frame.transformation() == Transform::Flipped180 { 1.0f32 } else { 0.0 };
        uniforms.push(Uniform::new("clip_flip", flip));
        frame.override_default_tex_program(self.program.clone(), uniforms);
        let res = RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache);
        frame.clear_tex_program_override();
        res
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        // Must go through the shader, never direct scan-out.
        None
    }
}
