//! The stream's picture, drawn straight on the graphics card (the owner, Dec 12, 2026: PC Remote Play "super laggy"
//! next to Moonlight). iced's own image widget uploads a picture this big (8 MB at 1080p) on a background thread into
//! a new texture every frame and shows it two redraws later (and blank until then, so each frame had to be loaded
//! before it was shown: two or three screen refreshes, 30 to 50 ms, on top of everything else). Here one texture lives
//! as long as the stream and each new frame is written into it in the same redraw that shows it, as Moonlight's own
//! renderer does. Without the graphics card (iced drawing with the CPU) the image widget is still used.

use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{mouse, Rectangle};
use std::sync::Arc;
use std::time::Instant;

/// One decoded frame for the screen.
pub struct Pic {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// Which frame (a new one is written into the texture once).
    pub n: u64,
    /// When the player handed it over (Stats › Latency's "showing").
    pub made: Instant,
}

impl std::fmt::Debug for Pic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pic({}×{} #{})", self.w, self.h, self.n)
    }
}

/// The picture fitted into the space it's given, keeping its shape (the rest stays black): the quad's scale in x and y.
pub fn contain(fw: f32, fh: f32, bw: f32, bh: f32) -> (f32, f32) {
    if fw <= 0.0 || fh <= 0.0 || bw <= 0.0 || bh <= 0.0 {
        return (1.0, 1.0);
    }
    let (fa, ba) = (fw / fh, bw / bh);
    if fa > ba { (1.0, ba / fa) } else { (fa / ba, 1.0) }
}

/// The widget: the newest frame.
pub struct Video(pub Arc<Pic>);

impl<Message> shader::Program<Message> for Video {
    type State = ();
    type Primitive = Prim;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Prim {
        Prim(self.0.clone())
    }
}

#[derive(Debug)]
pub struct Prim(Arc<Pic>);

const SHADER: &str = r#"
struct U { scale: vec4<f32> };
@group(0) @binding(2) var<uniform> u: U;
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    let c = corners[i];
    var o: Out;
    o.pos = vec4<f32>(c.x * u.scale.x, c.y * u.scale.y, 0.0, 1.0);
    o.uv = vec2<f32>((c.x + 1.0) * 0.5, (1.0 - c.y) * 0.5);
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(tex, smp, i.uv).rgb, 1.0);
}
"#;

pub struct Pipe {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    format: wgpu::TextureFormat,
    /// The texture, its bind group and size (made again only when the picture's size changes).
    tex: Option<(wgpu::Texture, wgpu::BindGroup, u32, u32)>,
    /// The frame last written into it.
    last: u64,
}

impl shader::Pipeline for Pipe {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, target: wgpu::TextureFormat) -> Self {
        // The frame's bytes are sRGB already: read as they are into a target of the same kind, so nothing is converted.
        let format = if target.is_srgb() { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("prp picture"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("prp picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("prp picture"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("prp picture"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState { format: target, blend: Some(wgpu::BlendState::REPLACE), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("prp picture"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prp picture"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !WORKS.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("hearth-pc-remote-play: the picture is drawn on the graphics card (its own texture, {format:?})");
        }
        Pipe { pipeline, layout, sampler, uniform, format, tex: None, last: u64::MAX }
    }
}

/// The graphics-card path has drawn (its pipeline was made): iced is drawing with wgpu.
pub static WORKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl shader::Primitive for Prim {
    type Pipeline = Pipe;

    fn prepare(&self, p: &mut Pipe, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, _viewport: &Viewport) {
        let f = &self.0;
        if f.w == 0 || f.h == 0 || f.rgba.len() < (f.w * f.h * 4) as usize {
            return;
        }
        if p.tex.as_ref().map(|t| (t.2, t.3) != (f.w, f.h)).unwrap_or(true) {
            let size = wgpu::Extent3d { width: f.w, height: f.h, depth_or_array_layers: 1 };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("prp picture"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: p.format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("prp picture"),
                layout: &p.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&p.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: p.uniform.as_entire_binding() },
                ],
            });
            p.tex = Some((texture, group, f.w, f.h));
            p.last = u64::MAX;
        }
        if p.last != f.n {
            if let Some((texture, _, w, h)) = &p.tex {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    &f.rgba[..(w * h * 4) as usize],
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(*h) },
                    wgpu::Extent3d { width: *w, height: *h, depth_or_array_layers: 1 },
                );
            }
            p.last = f.n;
            prp::stream::shown(f.made);
        }
        let (sx, sy) = contain(f.w as f32, f.h as f32, bounds.width, bounds.height);
        let mut u = [0u8; 16];
        u[0..4].copy_from_slice(&sx.to_ne_bytes());
        u[4..8].copy_from_slice(&sy.to_ne_bytes());
        queue.write_buffer(&p.uniform, 0, &u);
    }

    fn draw(&self, p: &Pipe, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((_, group, _, _)) = &p.tex {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..1);
        }
        true
    }
}

/// The picture as a widget, filling its space (the rest black behind it).
pub fn widget<'a, M: 'a>(v: Arc<Pic>) -> iced::Element<'a, M> {
    iced::widget::Shader::<M, Video>::new(Video(v)).width(iced::Length::Fill).height(iced::Length::Fill).into()
}

/// Frames given to the graphics card's path before it has drawn once.
static TRIED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Draws with the graphics card's path: it has drawn (iced is drawing with wgpu), or this app was told to draw with
/// the graphics card and the path gets its first 30 frames to show it works. If it hasn't drawn by then (iced fell
/// back to the CPU), the image widget shows the picture from then on: never a black screen.
pub fn gpu() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if WORKS.load(Relaxed) {
        return true;
    }
    decide(false, hearth_ui::app::renderer("hearth-pc-remote-play") == "gpu", TRIED.fetch_add(1, Relaxed))
}

/// The choice, from whether the path has drawn, whether the graphics card was picked, and the frames tried so far.
pub fn decide(works: bool, gpu_picked: bool, tried: u32) -> bool {
    works || (gpu_picked && tried < 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_never_gets_a_black_picture() {
        assert!(decide(true, false, 1000), "it drew: keep drawing");
        assert!(decide(false, true, 0) && decide(false, true, 29), "the graphics card's first 30 frames");
        assert!(!decide(false, true, 30), "never drew: the image widget from then on");
        assert!(!decide(false, false, 0), "drawing with the CPU: the image widget straight away");
    }

    #[test]
    fn the_picture_keeps_its_shape() {
        assert_eq!(contain(1920.0, 1080.0, 1920.0, 1080.0), (1.0, 1.0));
        let (x, y) = contain(1920.0, 1080.0, 1280.0, 800.0);
        assert!((x - 1.0).abs() < 1e-6 && (y - 0.9).abs() < 1e-3, "16:9 on the Ally's 16:10: black bars above and below ({x}, {y})");
        let (x, y) = contain(1280.0, 800.0, 1920.0, 1080.0);
        assert!((y - 1.0).abs() < 1e-6 && (x - 0.9).abs() < 1e-3, "16:10 on 16:9: bars at the sides ({x}, {y})");
        assert_eq!(contain(0.0, 0.0, 100.0, 100.0), (1.0, 1.0));
    }
}
