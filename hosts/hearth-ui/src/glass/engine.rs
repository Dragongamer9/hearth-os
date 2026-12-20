//! The glass on the graphics card: the material, the shapes, and iced's custom primitive that draws them with
//! glass.wgsl. Lengths here are in points (iced's logical pixels); they're turned into the screen's pixels when the
//! primitive is prepared, so the glass is as sharp at 150 % and 200 % as at 100 %.
//!
//! The material presets and the corner shapes are adapted from rust-glass
//! (https://github.com/MasterKPG/rust-glass, crates/rust-glass/src/material.rs), Copyright (c) 2026 Mohammad Amara,
//! MIT License (THIRD-PARTY.md in this folder).

use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Color, Point, Rectangle, Size};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const SHADER: &str = include_str!("glass.wgsl");

/// The uniform block's size: 17 rows, 6 glass shapes of 3 rows and 12 backdrop shapes of 3 rows, 16 bytes a row.
pub const MAX_SHAPES: usize = 6;
pub const MAX_BACKS: usize = 12;
pub const ROWS: usize = 17 + MAX_SHAPES * 3 + MAX_BACKS * 3;
pub const BYTES: usize = ROWS * 16;

/// The glass couldn't be made on this graphics card (its shader or pipeline was refused): every glass widget draws
/// today's glass from then on (red flag 22: nothing missing makes an app fail).
static BROKEN: AtomicBool = AtomicBool::new(false);

pub fn broken() -> bool {
    BROKEN.load(Ordering::Relaxed)
}

/// The optical parameters (rust-glass Material). Lengths in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub refraction: f32,
    pub depth: f32,
    pub outer_refraction: f32,
    pub outer_depth: f32,
    pub pinch: f32,
    pub pinch_width: f32,
    pub sideways: f32,
    pub dispersion: f32,
    pub corner_dispersion: f32,
    pub blur: f32,
    pub magnify: f32,
    pub light_range: (f32, f32),
    pub dark_range: (f32, f32),
    pub saturation: f32,
    pub rim: f32,
    pub rim_width: f32,
    pub rim_base: f32,
    pub dark_edge: f32,
    pub light_spill: f32,
    pub inner_glow: f32,
    pub inner_shadow: f32,
    pub shadow: f32,
    pub shadow_radius: f32,
    pub shadow_y: f32,
    pub shadow_tint: f32,
    pub tint_follow: f32,
}

impl Material {
    /// Controls: buttons, bars.
    pub const REGULAR: Material = Material {
        refraction: 17.0,
        depth: 13.0,
        outer_refraction: 3.0,
        outer_depth: 4.0,
        pinch: 0.0,
        pinch_width: 20.0,
        sideways: 0.0,
        dispersion: 0.10,
        corner_dispersion: 0.0,
        blur: 4.2,
        magnify: 1.0,
        light_range: (0.62, 1.0),
        dark_range: (0.06, 0.52),
        saturation: 1.45,
        rim: 0.75,
        rim_width: 0.8,
        rim_base: 0.34,
        dark_edge: 0.22,
        light_spill: 0.18,
        inner_glow: 0.16,
        inner_shadow: 0.05,
        shadow: 0.16,
        shadow_radius: 16.0,
        shadow_y: 6.0,
        shadow_tint: 0.35,
        tint_follow: 1.0,
    };

    /// Panels, cards, dialogs: thicker, a deeper shadow and softer light.
    pub const THICK: Material = Material {
        refraction: 34.0,
        depth: 26.0,
        outer_refraction: 4.0,
        outer_depth: 5.0,
        blur: 11.0,
        light_range: (0.68, 1.0),
        dark_range: (0.09, 0.44),
        saturation: 1.6,
        shadow: 0.26,
        shadow_radius: 34.0,
        shadow_y: 14.0,
        light_spill: 0.26,
        inner_glow: 0.10,
        ..Material::REGULAR
    };

    /// Clear glass that stays see-through (the Glass preview).
    pub const CLEAR: Material = Material {
        refraction: 24.0,
        depth: 18.0,
        outer_refraction: 4.0,
        outer_depth: 4.0,
        dispersion: 0.20,
        blur: 0.5,
        light_range: (0.10, 1.0),
        dark_range: (0.04, 0.92),
        saturation: 1.25,
        rim: 0.85,
        inner_glow: 0.12,
        inner_shadow: 0.07,
        ..Material::REGULAR
    };

    /// The lens a slider's thumb turns into while held.
    pub const LENS: Material = Material {
        refraction: 20.0,
        depth: 9.4,
        outer_refraction: 6.0,
        outer_depth: 1.6,
        dispersion: 0.17,
        blur: 0.0,
        light_range: (0.15, 1.0),
        dark_range: (0.06, 1.0),
        saturation: 1.06,
        rim: 1.0,
        rim_width: 0.75,
        rim_base: 0.06,
        dark_edge: 0.92,
        light_spill: 0.0,
        inner_glow: 0.20,
        inner_shadow: 0.09,
        shadow: 0.17,
        shadow_radius: 9.0,
        shadow_y: 5.0,
        shadow_tint: 0.95,
        ..Material::REGULAR
    };

    /// A tab bar's selection while it moves: a clear blob with a raised shoulder.
    pub const BLOB: Material = Material {
        refraction: 24.0,
        depth: 8.0,
        outer_refraction: 0.0,
        outer_depth: 2.0,
        pinch: 6.0,
        pinch_width: 26.0,
        dispersion: 1.2,
        corner_dispersion: 0.3,
        light_range: (0.0, 1.0),
        dark_range: (0.0, 1.0),
        saturation: 1.05,
        rim: 0.55,
        rim_width: 0.6,
        rim_base: 0.12,
        dark_edge: 0.0,
        inner_glow: 0.05,
        inner_shadow: 0.0,
        shadow: 0.13,
        shadow_radius: 11.0,
        shadow_y: 5.0,
        shadow_tint: 0.2,
        ..Material::LENS
    };

    /// A slider's knob at rest: an opaque, frosted thumb (rust-glass thumb.rs thumb_glass's `rest`).
    pub const KNOB: Material = Material {
        refraction: 0.0,
        outer_refraction: 0.0,
        dispersion: 0.0,
        blur: 9.0,
        inner_glow: 0.0,
        inner_shadow: 0.0,
        dark_edge: 0.0,
        rim: 1.0,
        rim_base: 0.3,
        rim_width: 0.6,
        light_spill: 0.0,
        shadow: 0.15,
        shadow_radius: 9.0,
        shadow_y: 2.5,
        shadow_tint: 0.0,
        tint_follow: 0.0,
        ..Material::LENS
    };

    /// Between two materials (a knob lifting into a lens).
    pub fn lerp(&self, o: &Material, t: f32) -> Material {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Material {
            refraction: l(self.refraction, o.refraction),
            depth: l(self.depth, o.depth),
            outer_refraction: l(self.outer_refraction, o.outer_refraction),
            outer_depth: l(self.outer_depth, o.outer_depth),
            pinch: l(self.pinch, o.pinch),
            pinch_width: l(self.pinch_width, o.pinch_width),
            sideways: l(self.sideways, o.sideways),
            dispersion: l(self.dispersion, o.dispersion),
            corner_dispersion: l(self.corner_dispersion, o.corner_dispersion),
            blur: l(self.blur, o.blur),
            magnify: l(self.magnify, o.magnify),
            light_range: (l(self.light_range.0, o.light_range.0), l(self.light_range.1, o.light_range.1)),
            dark_range: (l(self.dark_range.0, o.dark_range.0), l(self.dark_range.1, o.dark_range.1)),
            saturation: l(self.saturation, o.saturation),
            rim: l(self.rim, o.rim),
            rim_width: l(self.rim_width, o.rim_width),
            rim_base: l(self.rim_base, o.rim_base),
            dark_edge: l(self.dark_edge, o.dark_edge),
            light_spill: l(self.light_spill, o.light_spill),
            inner_glow: l(self.inner_glow, o.inner_glow),
            inner_shadow: l(self.inner_shadow, o.inner_shadow),
            shadow: l(self.shadow, o.shadow),
            shadow_radius: l(self.shadow_radius, o.shadow_radius),
            shadow_y: l(self.shadow_y, o.shadow_y),
            shadow_tint: l(self.shadow_tint, o.shadow_tint),
            tint_follow: l(self.tint_follow, o.tint_follow),
        }
    }

    /// The light path for weak graphics cards (red flag 19): no colour dispersion, no light-tinted shadow, a single
    /// look-up per pixel (the shader also skips its multi-sample there).
    pub fn light(mut self) -> Material {
        self.dispersion = 0.0;
        self.corner_dispersion = 0.0;
        self.shadow_tint = 0.0;
        self.light_spill = 0.0;
        self
    }
}

/// A corner (rust-glass Corner): continuous corners like a circle of this radius, or a capsule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Corner {
    Radius(f32),
    Capsule,
}

impl Corner {
    /// The superellipse's radii and power for a rectangle of `size` (rust-glass Corner::resolve).
    pub fn resolve(self, size: Size) -> ((f32, f32), f32) {
        let half = size.width.min(size.height) * 0.5;
        match self {
            Corner::Capsule => {
                let k = ((size.width.max(size.height) / size.width.min(size.height).max(0.1)) - 1.0).clamp(0.0, 0.3) / 0.3;
                let rx = (half * 1.16).min(size.width * 0.5);
                let ry = (half * 1.16).min(size.height * 0.5);
                ((half + (rx - half) * k, half + (ry - half) * k), 2.0 + 0.18 * k)
            }
            Corner::Radius(r) => {
                let want = r * 1.35;
                let k = ((half - r).max(0.0) / (want - r).max(0.01)).clamp(0.0, 1.0);
                let base = r.min(half);
                let v = (base + (want - base) * k).max(0.01);
                ((v, v), 2.0 + 0.83 * k)
            }
        }
    }
}

/// One shape of the glass (several fuse like drops): its rectangle in points from the widget's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub rect: Rectangle,
    pub corner: Corner,
    /// This part's colour (alpha: strength).
    pub tint: Color,
}

/// A shape of the backdrop the glass bends: the widget's own parts under it (a slider's track), or the lower glass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Back {
    pub rect: Rectangle,
    pub corner: Corner,
    pub color: Color,
    /// The lower glass (glass over glass), not a filled shape.
    pub lower: bool,
}

/// Everything one glass draw needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Glass {
    pub shapes: Vec<Shape>,
    pub material: Material,
    /// How far apart shapes still pull together (points); 0: they don't fuse.
    pub fuse: f32,
    pub backs: Vec<Back>,
    /// Paint the backdrop shapes outside the glass too (the widget draws its own track, preview or bar).
    pub paint_backdrop: bool,
    /// With paint_backdrop: paint the window background too (a picture), not only the shapes (a slider on a row).
    pub paint_background: bool,
    /// The lower glass: tint strength, rim, blur (points).
    pub lower: (f32, f32, f32),
    /// The window's background (top, bottom) and a soft light in it: center (points), radius, strength, colour.
    pub bg: (Color, Color),
    pub ambient: Option<(Point, f32, f32, Color)>,
    pub dark: bool,
    /// 0..1: how present the glass is (a lens fading in).
    pub opacity: f32,
    /// How solid the body is: 1 on an opaque window, the see-through alpha on Firebox.
    pub body_alpha: f32,
    pub brightness: f32,
    pub light_bend: f32,
    /// Press light: where (points), strength, radius.
    pub glow: Option<(Point, f32, f32)>,
    /// The weak graphics card path.
    pub light_path: bool,
    /// Room around the widget for the shadow (points): the primitive is this much bigger on each side.
    pub margin: f32,
}

impl Glass {
    pub fn new(shapes: Vec<Shape>, material: Material, bg: (Color, Color), dark: bool) -> Glass {
        Glass {
            shapes,
            material,
            fuse: 0.0,
            backs: Vec::new(),
            paint_backdrop: false,
            paint_background: false,
            lower: (0.0, 0.0, 0.0),
            bg,
            ambient: None,
            dark,
            opacity: 1.0,
            body_alpha: 1.0,
            brightness: 0.0,
            light_bend: 0.0,
            glow: None,
            light_path: false,
            margin: 0.0,
        }
    }

    /// The uniform block for a primitive of `size` points at `scale` pixels per point (`srgb`: the target stores
    /// sRGB). Shapes are moved by the margin, so (0, 0) is the widget's top left.
    pub fn pack(&self, size: Size, scale: f32, srgb: bool) -> Vec<u8> {
        let s = scale.max(0.1);
        let m = if self.light_path { self.material.light() } else { self.material };
        let mut f: Vec<f32> = Vec::with_capacity(ROWS * 4);
        let mut row = |v: [f32; 4]| f.extend_from_slice(&v);
        let off = self.margin;
        let px = |p: Point| [(p.x + off) * s, (p.y + off) * s];
        let lin = |c: Color| [c.r, c.g, c.b, c.a];
        let range = if self.dark { m.dark_range } else { m.light_range };
        row([size.width * s, size.height * s, s, if srgb { 1.0 } else { 0.0 }]);
        // the light comes from the top left, as rust-glass's default
        row([-0.45, -0.893, if self.light_path { 1.0 } else { 0.0 }, self.body_alpha.clamp(0.0, 1.0)]);
        row(lin(self.bg.0));
        row(lin(self.bg.1));
        match self.ambient {
            Some((c, r, k, col)) => {
                let c = px(c);
                row([c[0], c[1], r * s, k]);
                row(lin(col));
            }
            None => {
                row([0.0, 0.0, 1.0, 0.0]);
                row([0.0; 4]);
            }
        }
        row([m.refraction * s, m.depth * s, m.outer_refraction * s, m.outer_depth * s]);
        row([m.dispersion, m.blur * s, m.magnify, self.opacity.clamp(0.0, 1.0)]);
        row([range.0, range.1, m.saturation, self.light_bend]);
        row([m.rim, m.rim_width * s, m.dark_edge, m.light_spill]);
        row([m.inner_glow, m.inner_shadow, self.brightness, m.rim_base]);
        let first = self.shapes.first().map(|sh| sh.rect.center()).unwrap_or(Point::ORIGIN);
        let o = px(first);
        row([m.pinch * s, m.pinch_width * s, o[0], o[1]]);
        row([m.shadow, m.shadow_radius * s, m.shadow_y * s, m.shadow_tint]);
        match self.glow {
            Some((g, k, r)) => {
                let g = px(g);
                row([g[0], g[1], k, r * s]);
            }
            None => row([0.0, 0.0, 0.0, 1.0]),
        }
        row([m.sideways, m.corner_dispersion, if self.dark { 1.0 } else { 0.0 }, m.tint_follow]);
        let n = self.shapes.len().clamp(1, MAX_SHAPES);
        let nb = self.backs.len().min(MAX_BACKS);
        row([n as f32, nb as f32, self.fuse * s, match (self.paint_backdrop, self.paint_background) {
            (false, _) => 0.0,
            (true, true) => 1.0,
            (true, false) => 2.0,
        }]);
        row([self.lower.0, self.lower.1, self.lower.2 * s, 0.0]);
        for i in 0..MAX_SHAPES {
            match self.shapes.get(i) {
                Some(sh) => {
                    let c = px(sh.rect.center());
                    let ((rx, ry), pw) = sh.corner.resolve(sh.rect.size());
                    row([c[0], c[1], sh.rect.width * 0.5 * s, sh.rect.height * 0.5 * s]);
                    row([rx * s, ry * s, pw, 0.0]);
                    row(lin(sh.tint));
                }
                None => {
                    row([-1e4, -1e4, 1.0, 1.0]);
                    row([1.0, 1.0, 2.0, 0.0]);
                    row([0.0; 4]);
                }
            }
        }
        for i in 0..MAX_BACKS {
            match self.backs.get(i) {
                Some(b) => {
                    let c = px(b.rect.center());
                    let ((rx, ry), pw) = b.corner.resolve(b.rect.size());
                    row([c[0], c[1], b.rect.width * 0.5 * s, b.rect.height * 0.5 * s]);
                    row([rx * s, ry * s, pw, if b.lower { 1.0 } else { 0.0 }]);
                    row(lin(b.color));
                }
                None => {
                    row([0.0; 4]);
                    row([1.0, 1.0, 2.0, 0.0]);
                    row([0.0; 4]);
                }
            }
        }
        debug_assert_eq!(f.len(), ROWS * 4);
        f.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
}

// ------------------------------------------------------------------ iced's primitive

/// One glass draw, handed to iced (wgpu). Which slot of the frame's uniform buffer it took is kept here between
/// prepare and draw.
#[derive(Debug)]
pub struct Primitive {
    pub glass: Glass,
    slot: AtomicU32,
}

impl Primitive {
    pub fn new(glass: Glass) -> Primitive {
        Primitive { glass, slot: AtomicU32::new(u32::MAX) }
    }
}

struct Ready {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    stride: u64,
    cap: u32,
}

/// The glass pipeline, made once per window; `None` inside when the graphics card refused it.
pub struct Pipeline {
    ready: Option<Ready>,
    srgb: bool,
    next: u32,
    staged: Vec<u8>,
}

/// The shader checked before the graphics card sees it (CI's test runs the same check): Some(why) when it's refused.
pub fn check_shader() -> Option<String> {
    let module = match wgpu::naga::front::wgsl::parse_str(SHADER) {
        Ok(m) => m,
        Err(e) => return Some(e.emit_to_string(SHADER)),
    };
    let mut v = wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::empty());
    v.validate(&module).err().map(|e| format!("{e:?}"))
}

fn make_bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, stride: u64, cap: u32) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hearth glass uniforms"),
        size: stride * cap as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("hearth glass"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &buffer, offset: 0, size: wgpu::BufferSize::new(BYTES as u64) }),
        }],
    });
    (buffer, bind)
}

fn make(device: &wgpu::Device, format: wgpu::TextureFormat) -> Result<Ready, String> {
    if let Some(why) = check_shader() {
        return Err(why);
    }
    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("hearth glass"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hearth glass"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(BYTES as u64) },
            count: None,
        }],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("hearth glass"), bind_group_layouts: &[&layout], push_constant_ranges: &[] });
    let blend = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("hearth glass"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: blend, alpha: blend }), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview: None,
        cache: None,
    });
    let align = device.limits().min_uniform_buffer_offset_alignment.max(16) as u64;
    let stride = (BYTES as u64).div_ceil(align) * align;
    let (buffer, bind) = make_bind(device, &layout, stride, 16);
    if let Some(e) = futures::executor::block_on(device.pop_error_scope()) {
        return Err(e.to_string());
    }
    Ok(Ready { pipeline, layout, buffer, bind, stride, cap: 16 })
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Pipeline {
        let ready = match make(device, format) {
            Ok(r) => {
                eprintln!("hearth-ui: Liquid Glass drawn on the graphics card");
                Some(r)
            }
            Err(why) => {
                BROKEN.store(true, Ordering::Relaxed);
                eprintln!("hearth-ui: Liquid Glass can't be drawn on this graphics card, so the apps keep today's glass: {}", why.chars().take(400).collect::<String>());
                None
            }
        };
        Pipeline { ready, srgb: format.is_srgb(), next: 0, staged: Vec::new() }
    }

    fn trim(&mut self) {
        self.next = 0;
        self.staged.clear();
    }
}

impl shader::Primitive for Primitive {
    type Pipeline = Pipeline;

    fn prepare(&self, pipe: &mut Pipeline, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
        let srgb = pipe.srgb;
        let Some(r) = pipe.ready.as_mut() else { return };
        let slot = pipe.next;
        pipe.next += 1;
        let bytes = self.glass.pack(bounds.size(), viewport.scale_factor() as f32, srgb);
        let stride = r.stride as usize;
        pipe.staged.resize((slot as usize + 1) * stride, 0);
        pipe.staged[slot as usize * stride..slot as usize * stride + bytes.len()].copy_from_slice(&bytes);
        if slot >= r.cap {
            // more glass this frame than room: a bigger buffer, with this frame's earlier slots written again
            let cap = (slot + 1).next_power_of_two().max(r.cap * 2);
            let (buffer, bind) = make_bind(device, &r.layout, r.stride, cap);
            r.buffer = buffer;
            r.bind = bind;
            r.cap = cap;
            queue.write_buffer(&r.buffer, 0, &pipe.staged);
        } else {
            queue.write_buffer(&r.buffer, slot as u64 * r.stride, &bytes);
        }
        self.slot.store(slot, Ordering::Relaxed);
    }

    fn draw(&self, pipe: &Pipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let slot = self.slot.load(Ordering::Relaxed);
        if let Some(r) = pipe.ready.as_ref() {
            if slot < r.cap {
                pass.set_pipeline(&r.pipeline);
                pass.set_bind_group(0, &r.bind, &[(slot as u64 * r.stride) as u32]);
                pass.draw(0..4, 0..1);
            }
        }
        true
    }
}

/// A shader Program that hands iced one ready primitive (the glass widgets draw it at their own bounds).
pub struct Once(pub std::cell::RefCell<Option<Glass>>);

impl<M> shader::Program<M> for Once {
    type State = ();
    type Primitive = Primitive;

    fn draw(&self, _: &(), _: iced::mouse::Cursor, _: Rectangle) -> Primitive {
        Primitive::new(self.0.borrow_mut().take().unwrap_or_else(|| Glass::new(vec![], Material::REGULAR, (Color::TRANSPARENT, Color::TRANSPARENT), true)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_compiles() {
        // the same check the pipeline makes before the graphics card sees it (naga, wgpu's own shader compiler)
        assert_eq!(check_shader(), None);
        for entry in ["fn vs(", "fn fs(", "var<uniform> u: U"] {
            assert!(SHADER.contains(entry), "{entry}");
        }
        // the credit stays with the adapted code
        assert!(SHADER.contains("rust-glass") && SHADER.contains("MIT"));
    }

    #[test]
    fn the_uniform_block_matches_the_shader() {
        // 17 rows before the shapes, as U in glass.wgsl lists them
        let head = SHADER.split("struct U {").nth(1).unwrap().split("shapes:").next().unwrap();
        assert_eq!(head.matches(": vec4f").count(), 17);
        assert!(SHADER.contains(&format!("array<Shape, {MAX_SHAPES}>")) && SHADER.contains(&format!("array<Back, {MAX_BACKS}>")));
        let g = Glass::new(vec![Shape { rect: Rectangle::new(Point::new(10.0, 10.0), Size::new(80.0, 30.0)), corner: Corner::Capsule, tint: Color::WHITE }], Material::REGULAR, (Color::BLACK, Color::BLACK), true);
        let b = g.pack(Size::new(100.0, 50.0), 1.5, false);
        assert_eq!(b.len(), BYTES);
        let f = |i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        // points become pixels at 150 %
        assert_eq!((f(0), f(1), f(2)), (150.0, 75.0, 1.5));
        // the first shape's center (row 17) in pixels
        assert_eq!((f(17 * 4), f(17 * 4 + 1)), (75.0, 37.5));
    }

    #[test]
    fn the_light_path_drops_dispersion_and_the_tinted_shadow() {
        let m = Material::BLOB.light();
        assert_eq!((m.dispersion, m.corner_dispersion, m.shadow_tint, m.light_spill), (0.0, 0.0, 0.0, 0.0));
        let mut g = Glass::new(vec![], Material::BLOB, (Color::BLACK, Color::BLACK), true);
        g.light_path = true;
        let b = g.pack(Size::new(10.0, 10.0), 1.0, false);
        let f = |i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(f(6), 1.0, "quality: light");
        assert_eq!(f(7 * 4), 0.0, "no dispersion");
    }

    #[test]
    fn corners_follow_rust_glass() {
        let ((rx, ry), p) = Corner::Capsule.resolve(Size::new(40.0, 40.0));
        assert_eq!((rx, ry, p), (20.0, 20.0, 2.0), "a square capsule is a circle");
        let (_, p) = Corner::Radius(8.0).resolve(Size::new(200.0, 100.0));
        assert!((p - 2.83).abs() < 1e-4, "continuous corners");
    }
}
