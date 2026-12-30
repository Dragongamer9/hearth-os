//! HDR output: offscreen FP16 composition, PQ encoding and the DRM connector
//! properties that switch the display into HDR10 mode.

use smithay::{
    backend::{
        allocator::Fourcc,
        drm::DrmDevice,
        renderer::{
            Bind, Offscreen,
            damage::OutputDamageTracker,
            element::{Element, Id, Kind, RenderElement, RenderElementStates, UnderlyingStorage},
            gles::{GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform},
            utils::{CommitCounter, DamageSet, OpaqueRegions},
        },
    },
    reexports::drm::control::{AtomicCommitFlags, Device as ControlDevice, atomic::AtomicModeReq, connector, property},
    utils::{Buffer, Physical, Rectangle, Scale, Size, Transform},
};
use tracing::{info, warn};

use crate::{color::Programs, render::LumenElement};

/// Composites into an FP16 texture and exposes it as one PQ-encoding element.
pub struct HdrPipeline {
    texture: GlesTexture,
    tracker: OutputDamageTracker,
    size: Size<i32, Physical>,
    id: Id,
    commit: CommitCounter,
    encode: GlesTexProgram,
}

impl HdrPipeline {
    pub fn new(renderer: &mut GlesRenderer, programs: &Programs, size: Size<i32, Physical>, scale: f64) -> Result<Self, GlesError> {
        let buffer_size = size.to_logical(1).to_buffer(1, Transform::Normal);
        let texture = Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr16161616f, buffer_size)?;
        Ok(HdrPipeline {
            texture,
            tracker: OutputDamageTracker::new(size, scale, Transform::Normal),
            size,
            id: Id::new(),
            commit: CommitCounter::default(),
            encode: programs.encode_pq.clone(),
        })
    }

    /// Renders `elements` into the scene buffer. Returns the element to hand to
    /// the DRM compositor and the per-element states (for presentation feedback).
    pub fn render(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &[LumenElement],
        sdr_white: f32,
        peak: f32,
    ) -> Result<(HdrElement, RenderElementStates), GlesError> {
        let states = {
            let mut fb = renderer.bind(&mut self.texture)?;
            // The texture keeps its contents between frames, so age 1 is exact.
            let res = self
                .tracker
                .render_output(renderer, &mut fb, 1, elements, [0.0, 0.0, 0.0, 1.0])
                .map_err(|e| match e {
                    smithay::backend::renderer::damage::Error::Rendering(e) => e,
                    smithay::backend::renderer::damage::Error::OutputNoMode(_) => GlesError::UnknownSize,
                })?;
            if res.damage.is_some_and(|d| !d.is_empty()) {
                self.commit.increment();
            }
            res.states
        };
        Ok((
            HdrElement {
                id: self.id.clone(),
                commit: self.commit,
                texture: self.texture.clone(),
                size: self.size,
                program: self.encode.clone(),
                uniforms: vec![Uniform::new("sdr_white", sdr_white), Uniform::new("peak", peak)],
            },
            states,
        ))
    }
}

#[derive(Debug, Clone)]
pub struct HdrElement {
    id: Id,
    commit: CommitCounter,
    texture: GlesTexture,
    size: Size<i32, Physical>,
    program: GlesTexProgram,
    uniforms: Vec<Uniform<'static>>,
}

impl Element for HdrElement {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.size.w as f64, self.size.h as f64).into())
    }
    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        Rectangle::from_size(self.size)
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        if commit == Some(self.commit) {
            DamageSet::default()
        } else {
            DamageSet::from_slice(&[self.geometry(scale)])
        }
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::from_slice(&[self.geometry(scale)])
    }
    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for HdrElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        _cache: Option<&smithay::utils::user_data::UserDataMap>,
    ) -> Result<(), GlesError> {
        frame.render_texture_from_to(
            &self.texture,
            src,
            dst,
            damage,
            opaque_regions,
            Transform::Normal,
            1.0,
            Some(&self.program),
            &self.uniforms,
        )
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// `struct hdr_metadata_infoframe` from `drm_mode.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct HdrMetadataInfoframe {
    eotf: u8,
    metadata_type: u8,
    display_primaries: [[u16; 2]; 3],
    white_point: [u16; 2],
    max_display_mastering_luminance: u16,
    min_display_mastering_luminance: u16,
    max_cll: u16,
    max_fall: u16,
}

/// `struct hdr_output_metadata` from `drm_mode.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct HdrOutputMetadata {
    metadata_type: u32,
    hdmi_metadata_type1: HdrMetadataInfoframe,
}

/// Luminance figures sent to the display, in nits.
#[derive(Debug, Clone, Copy)]
pub struct HdrMeta {
    pub max_nits: f32,
    pub max_fall_nits: f32,
    pub min_nits: f32,
}

fn chroma(v: f64) -> u16 {
    (v / 0.00002).round() as u16
}

fn find_prop(drm: &DrmDevice, conn: connector::Handle, name: &str) -> Option<(property::Handle, property::Info)> {
    let props = drm.get_properties(conn).ok()?;
    let (handles, _) = props.as_props_and_values();
    handles.iter().find_map(|&h| {
        let info = drm.get_property(h).ok()?;
        (info.name().to_str() == Ok(name)).then_some((h, info))
    })
}

fn enum_value(info: &property::Info, name: &str) -> Option<u64> {
    match info.value_type() {
        property::ValueType::Enum(values) => {
            let (_, entries) = values.values();
            entries
                .iter()
                .find(|e| e.name().to_str() == Ok(name))
                .map(|e| e.value())
        }
        _ => None,
    }
}

/// Whether the connector exposes the properties HDR needs.
pub fn connector_supports_hdr(drm: &DrmDevice, conn: connector::Handle) -> bool {
    find_prop(drm, conn, "HDR_OUTPUT_METADATA").is_some()
        && find_prop(drm, conn, "Colorspace")
            .is_some_and(|(_, info)| enum_value(&info, "BT2020_RGB").is_some())
}

/// Switches a connector into (or out of) HDR10 signalling. Must be applied
/// while the connector's CRTC is being (re)configured, so it uses ALLOW_MODESET.
pub fn set_connector_hdr(drm: &DrmDevice, conn: connector::Handle, meta: Option<HdrMeta>) -> std::io::Result<()> {
    let mut req = AtomicModeReq::new();
    let raw: smithay::reexports::drm::control::RawResourceHandle = conn.into();

    if let Some((h, _)) = find_prop(drm, conn, "max bpc") {
        req.add_raw_property(raw, h, if meta.is_some() { 10 } else { 8 });
    }
    if let Some((h, info)) = find_prop(drm, conn, "Colorspace") {
        let name = if meta.is_some() { "BT2020_RGB" } else { "Default" };
        if let Some(v) = enum_value(&info, name) {
            req.add_raw_property(raw, h, v);
        }
    }
    if let Some((h, _)) = find_prop(drm, conn, "HDR_OUTPUT_METADATA") {
        let blob = match meta {
            Some(m) => {
                let data = HdrOutputMetadata {
                    metadata_type: 0,
                    hdmi_metadata_type1: HdrMetadataInfoframe {
                        // SMPTE ST 2084 (PQ).
                        eotf: 2,
                        metadata_type: 0,
                        // BT.2020 red, green, blue.
                        display_primaries: [
                            [chroma(0.708), chroma(0.292)],
                            [chroma(0.170), chroma(0.797)],
                            [chroma(0.131), chroma(0.046)],
                        ],
                        white_point: [chroma(0.3127), chroma(0.3290)],
                        max_display_mastering_luminance: m.max_nits.round() as u16,
                        min_display_mastering_luminance: (m.min_nits * 10000.0).round() as u16,
                        max_cll: m.max_nits.round() as u16,
                        max_fall: m.max_fall_nits.round() as u16,
                    },
                };
                match drm.create_property_blob(&data)? {
                    property::Value::Blob(id) => id,
                    _ => 0,
                }
            }
            None => 0,
        };
        req.add_raw_property(raw, h, blob);
    }
    match drm.atomic_commit(AtomicCommitFlags::ALLOW_MODESET, req) {
        Ok(()) => {
            info!(?conn, hdr = meta.is_some(), "connector colour properties applied");
            Ok(())
        }
        Err(err) => {
            warn!(?conn, "failed to apply HDR connector properties: {err}");
            Err(err)
        }
    }
}
