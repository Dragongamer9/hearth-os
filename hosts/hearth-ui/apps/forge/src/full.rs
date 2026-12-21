//! The finished model itself in the viewport (the owner's report, Dec 20, 2026: the viewport showed "dots" instead of
//! the finished figure: preview.json is the model cut to 14 000 faces with one flat colour per face). Once a model is
//! made, model.glb itself is read (every face, its UVs and its colour, normal, metal and roughness maps; vertex
//! colours too) and drawn on the graphics card with full.wgsl, from the same camera as the viewport's canvas under it
//! (which still draws the room, the floor and takes the dragging). The 14 000-face preview stays as the quick picture
//! while the real one loads or while it's being made, and as the fallback when the real one can't be drawn here (the
//! app draws with the processor, or the file can't be read): the viewport says why.
//!
//! Light at rest: the file is read once off the window's thread, put on the graphics card once, and drawn only when
//! the window is drawn again (turning, a new light), never on a timer.

use crate::view3d::Cam;
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{mouse, Rectangle};
use std::collections::HashMap;
use std::sync::Arc;

pub const SHADER: &str = include_str!("full.wgsl");
/// Textures larger than this are halved for the viewport (a 4K map shows no better in a window, and takes 4× the
/// graphics card's memory); the file itself is never changed.
pub const MAX_TEX: u32 = 2048;
/// Floats per point: place 3, normal 3, UV 2, colour 4.
pub const STRIDE: usize = 12;

/// A texture as RGBA, 8 bits a channel.
pub struct Tex {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// One material's faces (a range of the indices) with its maps (indices into Full::tex).
pub struct Part {
    pub first: u32,
    pub count: u32,
    pub base: Option<usize>,
    pub mr: Option<usize>,
    pub normal: Option<usize>,
    pub factor: [f32; 4],
    pub metal: f32,
    pub rough: f32,
}

/// model.glb ready to draw: one unit tall, centred on its floor (as preview.json is), Y up.
pub struct Full {
    pub verts: Vec<f32>,
    pub idx: Vec<u32>,
    pub parts: Vec<Part>,
    pub tex: Vec<Tex>,
    /// Which model this is (the pipeline puts a new one on the graphics card only when it changes).
    pub key: u64,
}

impl std::fmt::Debug for Full {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Full {{ points: {}, faces: {}, parts: {}, textures: {} }}", self.verts.len() / STRIDE, self.idx.len() / 3, self.parts.len(), self.tex.len())
    }
}

impl Full {
    pub fn faces(&self) -> usize {
        self.idx.len() / 3
    }
    /// The colour the textured model shows at point `i` (its colour map at its UV, times its vertex colour and the
    /// material's): what the graphics card samples there (tests: a textured model shows its texture).
    pub fn colour_at(&self, i: usize) -> Option<[u8; 3]> {
        let v = &self.verts[i * STRIDE..i * STRIDE + STRIDE];
        let part = self.parts.iter().find(|p| self.idx[p.first as usize..(p.first + p.count) as usize].contains(&(i as u32)))?;
        let mut c = [v[8] * part.factor[0], v[9] * part.factor[1], v[10] * part.factor[2]];
        if let Some(t) = part.base.and_then(|b| self.tex.get(b)) {
            let x = ((v[6].rem_euclid(1.0)) * t.w as f32).min(t.w as f32 - 1.0) as usize;
            let y = ((v[7].rem_euclid(1.0)) * t.h as f32).min(t.h as f32 - 1.0) as usize;
            let o = (y * t.w as usize + x) * 4;
            for (k, ck) in c.iter_mut().enumerate() {
                *ck *= t.rgba[o + k] as f32 / 255.0;
            }
        }
        Some([(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8])
    }
}

fn mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    // column-major, as glTF writes them: (a·b)[c][r] = Σ a[k][r]·b[c][k]
    let mut o = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            o[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    o
}

fn to_rgba(d: &gltf::image::Data) -> Option<Tex> {
    use gltf::image::Format as F;
    let n = (d.width * d.height) as usize;
    let p = &d.pixels;
    let mut out = vec![255u8; n * 4];
    let f16 = |i: usize| p[i * 2 + 1];
    let f32c = |i: usize| (f32::from_le_bytes([p[i * 4], p[i * 4 + 1], p[i * 4 + 2], p[i * 4 + 3]]).clamp(0.0, 1.0) * 255.0) as u8;
    for i in 0..n {
        let px: [u8; 4] = match d.format {
            F::R8 => [p[i], p[i], p[i], 255],
            F::R8G8 => [p[i * 2], p[i * 2 + 1], 0, 255],
            F::R8G8B8 => [p[i * 3], p[i * 3 + 1], p[i * 3 + 2], 255],
            F::R8G8B8A8 => [p[i * 4], p[i * 4 + 1], p[i * 4 + 2], p[i * 4 + 3]],
            F::R16 => [f16(i), f16(i), f16(i), 255],
            F::R16G16 => [f16(i * 2), f16(i * 2 + 1), 0, 255],
            F::R16G16B16 => [f16(i * 3), f16(i * 3 + 1), f16(i * 3 + 2), 255],
            F::R16G16B16A16 => [f16(i * 4), f16(i * 4 + 1), f16(i * 4 + 2), f16(i * 4 + 3)],
            F::R32G32B32FLOAT => [f32c(i * 3), f32c(i * 3 + 1), f32c(i * 3 + 2), 255],
            F::R32G32B32A32FLOAT => [f32c(i * 4), f32c(i * 4 + 1), f32c(i * 4 + 2), f32c(i * 4 + 3)],
        };
        out[i * 4..i * 4 + 4].copy_from_slice(&px);
    }
    let mut t = Tex { w: d.width, h: d.height, rgba: out };
    while t.w > MAX_TEX || t.h > MAX_TEX {
        t = halve(&t);
    }
    (t.w > 0 && t.h > 0).then_some(t)
}

/// Half as wide and high, each pixel the mean of the four under it.
fn halve(t: &Tex) -> Tex {
    let (w, h) = ((t.w / 2).max(1), (t.h / 2).max(1));
    let mut o = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let at = |xx: u32, yy: u32| t.rgba[((yy.min(t.h - 1) * t.w + xx.min(t.w - 1)) * 4 + c) as usize] as u32;
                let s = at(x * 2, y * 2) + at(x * 2 + 1, y * 2) + at(x * 2, y * 2 + 1) + at(x * 2 + 1, y * 2 + 1);
                o[((y * w + x) * 4 + c) as usize] = (s / 4) as u8;
            }
        }
    }
    Tex { w, h, rgba: o }
}

/// model.glb's bytes to a model ready to draw. Err says, in plain words, why it can't be drawn.
pub fn load(bytes: &[u8], key: u64) -> Result<Full, String> {
    let (doc, buffers, images) = gltf::import_slice(bytes).map_err(|e| format!("its file couldn't be read ({e})"))?;
    let mut verts: Vec<f32> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut parts: Vec<Part> = Vec::new();
    let mut tex: Vec<Tex> = Vec::new();
    let mut tex_of: HashMap<usize, Option<usize>> = HashMap::new();
    let mut want = |img: usize, tex: &mut Vec<Tex>| -> Option<usize> {
        *tex_of.entry(img).or_insert_with(|| {
            let t = images.get(img).and_then(to_rgba)?;
            tex.push(t);
            Some(tex.len() - 1)
        })
    };
    let ident = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let mut stack: Vec<(gltf::Node, [[f32; 4]; 4])> = match doc.default_scene().or_else(|| doc.scenes().next()) {
        Some(s) => s.nodes().map(|n| (n, ident)).collect(),
        None => doc.nodes().map(|n| (n, ident)).collect(),
    };
    while let Some((node, parent)) = stack.pop() {
        let m = mul(&parent, &node.transform().matrix());
        for c in node.children() {
            stack.push((c, m));
        }
        let Some(mesh) = node.mesh() else { continue };
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let r = prim.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
            let Some(pos) = r.read_positions() else { continue };
            let pos: Vec<[f32; 3]> = pos.collect();
            let base = (verts.len() / STRIDE) as u32;
            let nrm: Option<Vec<[f32; 3]>> = r.read_normals().map(|n| n.collect());
            let uv: Option<Vec<[f32; 2]>> = r.read_tex_coords(0).map(|t| t.into_f32().collect());
            let col: Option<Vec<[f32; 4]>> = r.read_colors(0).map(|c| c.into_rgba_f32().collect());
            let ids: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..pos.len() as u32).collect(),
            };
            // smooth normals worked out when the file has none
            let nrm = nrm.filter(|n| n.len() == pos.len()).unwrap_or_else(|| {
                let mut acc = vec![[0.0f32; 3]; pos.len()];
                for t in ids.chunks_exact(3) {
                    let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
                    let (u1, v1) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                    let n = [u1[1] * v1[2] - u1[2] * v1[1], u1[2] * v1[0] - u1[0] * v1[2], u1[0] * v1[1] - u1[1] * v1[0]];
                    for k in t {
                        for j in 0..3 {
                            acc[*k as usize][j] += n[j];
                        }
                    }
                }
                acc
            });
            for (i, p) in pos.iter().enumerate() {
                let w = [m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0], m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1], m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2]];
                let n0 = nrm[i];
                let n = [m[0][0] * n0[0] + m[1][0] * n0[1] + m[2][0] * n0[2], m[0][1] * n0[0] + m[1][1] * n0[1] + m[2][1] * n0[2], m[0][2] * n0[0] + m[1][2] * n0[1] + m[2][2] * n0[2]];
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
                let t = uv.as_ref().and_then(|u| u.get(i)).copied().unwrap_or([0.0, 0.0]);
                let c = col.as_ref().and_then(|c| c.get(i)).copied().unwrap_or([1.0, 1.0, 1.0, 1.0]);
                verts.extend_from_slice(&[w[0], w[1], w[2], n[0] / l, n[1] / l, n[2] / l, t[0], t[1], c[0], c[1], c[2], c[3]]);
            }
            let first = idx.len() as u32;
            idx.extend(ids.iter().filter(|i| (**i as usize) < pos.len()).map(|i| i + base));
            let mat = prim.material();
            let pbr = mat.pbr_metallic_roughness();
            let has_uv = uv.is_some();
            let bt = pbr.base_color_texture().filter(|_| has_uv).and_then(|t| want(t.texture().source().index(), &mut tex));
            let mr = pbr.metallic_roughness_texture().filter(|_| has_uv).and_then(|t| want(t.texture().source().index(), &mut tex));
            let nt = mat.normal_texture().filter(|_| has_uv).and_then(|t| want(t.texture().source().index(), &mut tex));
            parts.push(Part { first, count: idx.len() as u32 - first, base: bt, mr, normal: nt, factor: pbr.base_color_factor(), metal: pbr.metallic_factor(), rough: pbr.roughness_factor() });
        }
    }
    if idx.is_empty() {
        return Err("its file has no faces to draw".into());
    }
    // one unit tall, centred on its floor (as preview.json and the canvas have it)
    let n = verts.len() / STRIDE;
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for i in 0..n {
        for k in 0..3 {
            lo[k] = lo[k].min(verts[i * STRIDE + k]);
            hi[k] = hi[k].max(verts[i * STRIDE + k]);
        }
    }
    let h = (hi[1] - lo[1]).max(1e-6);
    let (cx, cz) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
    for i in 0..n {
        verts[i * STRIDE] = (verts[i * STRIDE] - cx) / h;
        verts[i * STRIDE + 1] = (verts[i * STRIDE + 1] - lo[1]) / h;
        verts[i * STRIDE + 2] = (verts[i * STRIDE + 2] - cz) / h;
    }
    Ok(Full { verts, idx, parts, tex, key })
}

/// What the viewport draws for the model on show (tests: a made model shows the real thing).
#[derive(Debug, Clone, PartialEq)]
pub enum Shows {
    /// model.glb itself, textured, on the graphics card.
    Real,
    /// The 14 000-face preview, with why (None: it's only the quick picture while the real one loads).
    Preview(Option<String>),
}

/// The real model when it's loaded and the graphics card draws (Real, Clay and Shape; Wire, Splat and Textures are
/// the canvas's own); otherwise the preview, with why when it isn't only for a moment.
pub fn shows(gpu: bool, done: bool, loaded: bool, failed: Option<&str>, view: &str) -> Shows {
    if !matches!(view, "real" | "clay" | "shape") || !done {
        return Shows::Preview(None);
    }
    if let Some(why) = failed {
        return Shows::Preview(Some(format!("The finished model can't be drawn here: {why}. This is a simplified preview; Open in viewer shows it whole.")));
    }
    if !gpu {
        return Shows::Preview(Some("This PC draws Hearth Forge with its processor, so the model shows simplified here. Open in viewer shows it whole, with its textures.".into()));
    }
    if loaded {
        Shows::Real
    } else {
        Shows::Preview(None)
    }
}

// ------------------------------------------------------------------ the graphics card

/// The shader checked before the graphics card sees it (CI's test runs the same check): Some(why) when it's refused.
pub fn check_shader() -> Option<String> {
    let module = match wgpu::naga::front::wgsl::parse_str(SHADER) {
        Ok(m) => m,
        Err(e) => return Some(e.emit_to_string(SHADER)),
    };
    let mut v = wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::empty());
    v.validate(&module).err().map(|e| format!("{e:?}"))
}

/// The program the viewport's shader widget runs: the model, the camera, the look and the light.
pub struct Program {
    pub full: Arc<Full>,
    pub cam: Cam,
    /// 0 Real, 1 Clay, 2 Shape.
    pub look: u32,
    /// The light's colour (0..1) and how strong.
    pub light: [f32; 4],
}

#[derive(Debug)]
pub struct Prim {
    full: Arc<Full>,
    cam: Cam,
    look: u32,
    light: [f32; 4],
}

impl<M> shader::Program<M> for Program {
    type State = ();
    type Primitive = Prim;

    fn draw(&self, _: &(), _: mouse::Cursor, _: Rectangle) -> Prim {
        Prim { full: self.full.clone(), cam: self.cam, look: self.look, light: self.light }
    }
}

struct Gpu {
    key: u64,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    parts: Vec<(wgpu::Buffer, wgpu::BindGroup, u32, u32, [f32; 4])>,
    _tex: Vec<wgpu::Texture>,
}

struct Ready {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: wgpu::Texture,
    flat: wgpu::Texture,
}

pub struct Pipeline {
    ready: Option<Ready>,
    srgb: bool,
    gpu: Option<Gpu>,
    depth: Option<(wgpu::Texture, wgpu::TextureView, (u32, u32))>,
    /// Where the widget is this frame, in the screen's pixels.
    rect: [f32; 4],
}

const UBYTES: u64 = 6 * 16;

fn one_px(device: &wgpu::Device, queue: &wgpu::Queue, rgba: [u8; 4], srgb: bool) -> wgpu::Texture {
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hearth forge 1px"),
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
        wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
    );
    t
}

fn make(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Result<Ready, String> {
    if let Some(why) = check_shader() {
        return Err(why);
    }
    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("hearth forge model"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
    let tex_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hearth forge model"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: wgpu::BufferSize::new(UBYTES) },
                count: None,
            },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            tex_entry(2),
            tex_entry(3),
            tex_entry(4),
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("hearth forge model"), bind_group_layouts: &[&layout], push_constant_ranges: &[] });
    let attrs = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 24, shader_location: 2 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 3 },
    ];
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("hearth forge model"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout { array_stride: (STRIDE * 4) as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs }],
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: true, depth_compare: wgpu::CompareFunction::Less, stencil: Default::default(), bias: Default::default() }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
        multiview: None,
        cache: None,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("hearth forge model"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let white = one_px(device, queue, [255, 255, 255, 255], true);
    let flat = one_px(device, queue, [128, 128, 255, 255], false);
    if let Some(e) = futures::executor::block_on(device.pop_error_scope()) {
        return Err(e.to_string());
    }
    Ok(Ready { pipeline, layout, sampler, white, flat })
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, r: &Ready, full: &Full) -> Gpu {
    let bytes = |f: &[f32]| f.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let vb = bytes(&full.verts);
    let vbuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hearth forge points"), size: vb.len().max(4) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    queue.write_buffer(&vbuf, 0, &vb);
    let ib: Vec<u8> = full.idx.iter().flat_map(|x| x.to_le_bytes()).collect();
    let ibuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hearth forge faces"), size: ib.len().max(4) as u64, usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    queue.write_buffer(&ibuf, 0, &ib);
    // each texture once, sRGB for colour maps (so the card reads them as light), plain for the others
    let colour_maps: Vec<usize> = full.parts.iter().filter_map(|p| p.base).collect();
    let max = device.limits().max_texture_dimension_2d;
    let mut texs: Vec<Option<wgpu::Texture>> = Vec::new();
    for (i, t) in full.tex.iter().enumerate() {
        if t.w > max || t.h > max {
            texs.push(None);
            continue;
        }
        let size = wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 };
        let tx = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hearth forge map"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if colour_maps.contains(&i) { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tx, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &t.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.w * 4), rows_per_image: Some(t.h) },
            size,
        );
        texs.push(Some(tx));
    }
    let view_of = |i: Option<usize>, fallback: &wgpu::Texture| -> (wgpu::TextureView, bool) {
        match i.and_then(|i| texs.get(i)).and_then(|t| t.as_ref()) {
            Some(t) => (t.create_view(&wgpu::TextureViewDescriptor::default()), true),
            None => (fallback.create_view(&wgpu::TextureViewDescriptor::default()), false),
        }
    };
    let mut parts = Vec::new();
    for p in &full.parts {
        let (bv, hb) = view_of(p.base, &r.white);
        let (mv, hm) = view_of(p.mr, &r.white);
        let (nv, hn) = view_of(p.normal, &r.flat);
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hearth forge material"), size: UBYTES, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hearth forge material"),
            layout: &r.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&r.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&bv) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&mv) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&nv) },
            ],
        });
        let has = [if hb { 1.0 } else { 0.0 }, if hm { 1.0 } else { 0.0 }, if hn { 1.0 } else { 0.0 }, 0.0];
        parts.push((ubuf, bind, p.first, p.count, has));
    }
    Gpu { key: full.key, vbuf, ibuf, parts, _tex: texs.into_iter().flatten().collect() }
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Pipeline {
        let ready = match make(device, queue, format) {
            Ok(r) => Some(r),
            Err(why) => {
                eprintln!("hearth-forge: the finished model can't be drawn on this graphics card, so the viewport keeps its preview: {}", why.chars().take(400).collect::<String>());
                BROKEN.store(true, std::sync::atomic::Ordering::Relaxed);
                None
            }
        };
        Pipeline { ready, srgb: format.is_srgb(), gpu: None, depth: None, rect: [0.0; 4] }
    }
}

static BROKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The graphics card refused the model's shader or pipeline (the viewport then keeps the preview and says so).
pub fn broken() -> bool {
    BROKEN.load(std::sync::atomic::Ordering::Relaxed)
}

impl shader::Primitive for Prim {
    type Pipeline = Pipeline;

    fn prepare(&self, pipe: &mut Pipeline, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
        let Some(r) = pipe.ready.as_ref() else { return };
        if pipe.gpu.as_ref().map(|g| g.key) != Some(self.full.key) {
            pipe.gpu = Some(upload(device, queue, r, &self.full));
        }
        let s = viewport.scale_factor() as f32;
        pipe.rect = [bounds.x * s, bounds.y * s, bounds.width * s, bounds.height * s];
        let ps = viewport.physical_size();
        let want = (ps.width.max(1), ps.height.max(1));
        if pipe.depth.as_ref().map(|d| d.2) != Some(want) {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hearth forge depth"),
                size: wgpu::Extent3d { width: want.0, height: want.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let v = t.create_view(&wgpu::TextureViewDescriptor::default());
            pipe.depth = Some((t, v, want));
        }
        let srgb = if pipe.srgb { 1.0 } else { 0.0 };
        if let Some(g) = pipe.gpu.as_ref() {
            for (ubuf, _, _, _, has) in &g.parts {
                let mut u: Vec<f32> = Vec::with_capacity(24);
                u.extend_from_slice(&[self.cam.yaw, self.cam.pitch, self.cam.zoom, self.look as f32]);
                u.extend_from_slice(&[bounds.width, bounds.height, self.cam.pan.0, self.cam.pan.1]);
                u.extend_from_slice(&self.light);
                u.extend_from_slice(&[has[0], has[1], has[2], srgb]);
                queue.write_buffer(ubuf, 0, &u.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
            }
            // each part's own colour, metal and roughness (after the shared rows above)
            for ((ubuf, ..), part) in g.parts.iter().zip(self.full.parts.iter()) {
                let mut u: Vec<f32> = Vec::with_capacity(8);
                u.extend_from_slice(&part.factor);
                u.extend_from_slice(&[part.metal, part.rough, 0.0, 0.0]);
                queue.write_buffer(ubuf, 64, &u.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
            }
        }
    }

    fn render(&self, pipe: &Pipeline, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip: &Rectangle<u32>) {
        let (Some(r), Some(g), Some((_, depth, size))) = (pipe.ready.as_ref(), pipe.gpu.as_ref(), pipe.depth.as_ref()) else { return };
        if clip.width == 0 || clip.height == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hearth forge model"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let [x, y, w, h] = pipe.rect;
        let (sw, sh) = (size.0 as f32, size.1 as f32);
        let (x0, y0) = (x.max(0.0).min(sw - 1.0), y.max(0.0).min(sh - 1.0));
        let (x1, y1) = ((x + w).min(sw), (y + h).min(sh));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        // the whole widget is the camera's frame (part of it may be off screen); the clip keeps it in its place
        let _ = (w, h);
        pass.set_viewport(x0, y0, x1 - x0, y1 - y0, 0.0, 1.0);
        pass.set_scissor_rect(clip.x, clip.y, clip.width.min(size.0.saturating_sub(clip.x)), clip.height.min(size.1.saturating_sub(clip.y)));
        pass.set_pipeline(&r.pipeline);
        pass.set_vertex_buffer(0, g.vbuf.slice(..));
        pass.set_index_buffer(g.ibuf.slice(..), wgpu::IndexFormat::Uint32);
        for (_, bind, first, count, _) in &g.parts {
            if *count == 0 {
                continue;
            }
            pass.set_bind_group(0, bind, &[]);
            pass.draw_indexed(*first..*first + *count, 0, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny model.glb: one square (two triangles) with UVs and a 2 × 2 colour map (red, green / blue, white),
    /// its picture embedded as a PNG, as the AI's textured models are.
    fn textured_glb() -> Vec<u8> {
        const PNG: [u8; 77] = [
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xfd, 0xd4, 0x9a, 0x73, 0x00, 0x00,
            0x00, 0x14, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xf8, 0xcf, 0xc0, 0xc0, 0x00, 0xc2, 0x0c, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x00, 0x1f, 0xee, 0x05, 0xfb, 0x60, 0x6c, 0x70, 0xf2, 0x00, 0x00, 0x00, 0x00,
            0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        let pos: [[f32; 3]; 4] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
        let uv: [[f32; 2]; 4] = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]];
        let ids: [u32; 6] = [0, 1, 2, 2, 1, 3];
        let mut bin: Vec<u8> = Vec::new();
        for p in pos {
            for x in p {
                bin.extend_from_slice(&x.to_le_bytes());
            }
        }
        for t in uv {
            for x in t {
                bin.extend_from_slice(&x.to_le_bytes());
            }
        }
        for i in ids {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        let png_at = bin.len();
        bin.extend_from_slice(&PNG);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let js = serde_json::json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "indices": 2, "material": 0}]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0}}],
            "textures": [{"source": 0}], "images": [{"bufferView": 3, "mimeType": "image/png"}],
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 48}, {"buffer": 0, "byteOffset": 48, "byteLength": 32}, {"buffer": 0, "byteOffset": 80, "byteLength": 24}, {"buffer": 0, "byteOffset": png_at, "byteLength": PNG.len()}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
                {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2"},
                {"bufferView": 2, "componentType": 5125, "count": 6, "type": "SCALAR"}
            ]
        });
        let mut j = serde_json::to_vec(&js).unwrap();
        while j.len() % 4 != 0 {
            j.push(b' ');
        }
        let mut out = Vec::new();
        out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&((12 + 8 + j.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend_from_slice(&(j.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        out.extend_from_slice(&j);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        out.extend_from_slice(&bin);
        out
    }

    #[test]
    fn a_textured_model_shows_its_texture_not_one_colour_a_face() {
        // the owner's report (Dec 20): a finished, textured model showed as coloured specks (14 000 faces, one flat
        // colour each). The viewport draws model.glb itself: every point keeps its UV and the colour map is read
        // there, so the square's four corners show the map's four colours.
        let f = load(&textured_glb(), 1).expect("the textured model loads");
        assert_eq!(f.faces(), 2, "every face of the file, none cut");
        assert_eq!(f.tex.len(), 1, "its colour map");
        assert_eq!((f.tex[0].w, f.tex[0].h), (2, 2));
        assert_eq!(f.parts[0].base, Some(0));
        assert_eq!(f.colour_at(0), Some([255, 0, 0]), "the map's top left is red");
        assert_eq!(f.colour_at(1), Some([0, 255, 0]), "its top right green");
        assert_eq!(f.colour_at(2), Some([0, 0, 255]), "its bottom left blue");
        assert_eq!(f.colour_at(3), Some([255, 255, 255]), "its bottom right white");
        // two faces, four different colours: not one flat colour a face
        // one unit tall, on its floor, centred (as the preview and the canvas have it)
        let ys: Vec<f32> = (0..4).map(|i| f.verts[i * STRIDE + 1]).collect();
        assert_eq!(ys.iter().cloned().fold(f32::MAX, f32::min), 0.0);
        assert_eq!(ys.iter().cloned().fold(f32::MIN, f32::max), 1.0);
        assert_eq!(f.verts[0], -0.5);
    }

    #[test]
    fn the_real_model_once_its_made_the_preview_only_meanwhile_or_with_why() {
        assert_eq!(shows(true, true, true, None, "real"), Shows::Real);
        assert_eq!(shows(true, true, true, None, "clay"), Shows::Real);
        assert_eq!(shows(true, true, false, None, "real"), Shows::Preview(None), "the quick picture while it loads");
        assert_eq!(shows(true, false, false, None, "real"), Shows::Preview(None), "while it's still being made");
        assert_eq!(shows(true, true, true, None, "wire"), Shows::Preview(None), "Wire is the canvas's own");
        assert!(matches!(shows(false, true, true, None, "real"), Shows::Preview(Some(w)) if w.contains("processor")));
        assert!(matches!(shows(true, true, false, Some("its file has no faces to draw"), "real"), Shows::Preview(Some(w)) if w.contains("no faces")));
    }

    #[test]
    fn a_broken_file_says_why() {
        assert!(load(b"not a model", 2).unwrap_err().contains("couldn't be read"));
    }

    #[test]
    fn the_shader_compiles() {
        assert_eq!(check_shader(), None);
    }

    #[test]
    fn big_maps_are_halved_for_the_viewport() {
        let t = Tex { w: 4, h: 2, rgba: vec![200; 32] };
        let h = halve(&t);
        assert_eq!((h.w, h.h), (2, 1));
        assert!(h.rgba.iter().all(|x| *x == 200));
    }
}
