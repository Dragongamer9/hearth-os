//! The real backend: DRM/KMS, libinput and libseat.

use std::{collections::HashMap, time::Duration};

#[path = "vrr.rs"]
mod vrr;

use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata, DrmEventTime, DrmNode, NodeType,
            compositor::{DrmCompositor, FrameFlags},
            exporter::gbm::{GbmFramebufferExporter, NodeFilter},
        },
        egl::{EGLContext, EGLDevice, EGLDisplay},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{ImportDma, ImportMemWl, gles::GlesRenderer},
        session::{Event as SessionEvent, Session, libseat::LibSeatSession},
        udev::{UdevBackend, UdevEvent, all_gpus, primary_gpu},
    },
    desktop::utils::OutputPresentationFeedback,
    output::{Mode as WlMode, Output, PhysicalProperties, Scale},
    reexports::{
        calloop::{EventLoop, LoopHandle, timer::{Timer, TimeoutAction}},
        drm::control::{Device as _, ModeTypeFlags, connector, crtc},
        input::{AccelProfile, DeviceCapability, Libinput},
        rustix::fs::OFlags,
        wayland_protocols::wp::presentation_time::server::wp_presentation_feedback,
        wayland_server::{Display, backend::GlobalId, protocol::wl_surface::WlSurface},
    },
    utils::{DeviceFd, Transform},
    wayland::{
        dmabuf::DmabufFeedbackBuilder,
        drm_syncobj::{DrmSyncobjState, supports_syncobj_eventfd},
        presentation::Refresh,
    },
};
use smithay_drm_extras::drm_scanner::{DrmScanEvent, DrmScanner};
use tracing::{error, info, warn};

use super::Backend;
use crate::{
    color::Programs,
    config::Config,
    edid::EdidInfo,
    hdr::{HdrMeta, HdrPipeline},
    state::{Lumen, OutputState, ostate},
};

type GbmDrmCompositor = DrmCompositor<
    GbmAllocator<DrmDeviceFd>,
    GbmFramebufferExporter<DrmDeviceFd>,
    Option<OutputPresentationFeedback>,
    DrmDeviceFd,
>;

const SDR_FORMATS: &[Fourcc] = &[Fourcc::Xrgb8888, Fourcc::Argb8888, Fourcc::Xbgr8888, Fourcc::Abgr8888];
const HDR_FORMATS: &[Fourcc] = &[
    Fourcc::Xrgb2101010,
    Fourcc::Argb2101010,
    Fourcc::Xbgr2101010,
    Fourcc::Abgr2101010,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RedrawState {
    Idle,
    Queued,
    WaitingVBlank,
    /// Nothing was damaged; waiting out an estimated frame before callbacks.
    WaitingTimer,
}

struct Surface {
    output: Output,
    connector: connector::Handle,
    compositor: GbmDrmCompositor,
    global: Option<GlobalId>,
    redraw: RedrawState,
    redraw_needed: bool,
    hdr: Option<HdrPipeline>,
    edid: EdidInfo,
    timer: vrr::OwnedTimer,
    /// When the last frame hit the screen, to aim animations at the next vblank.
    last_vblank: Option<std::time::Instant>,
    last_render: Option<std::time::Instant>,
    vrr_transition: vrr::Transition,
    vrr_transition_timer: vrr::OwnedTimer,
    vrr_redraw_timer: vrr::OwnedTimer,
    /// Retain commit priority across an outstanding pageflip.
    driver_commit_pending: bool,
    /// Frame pacing during the current animation, logged when it ends.
    anim_run: Option<AnimRun>,
}

struct AnimRun {
    last: std::time::Instant,
    frames: u32,
    late: u32,
    worst: Duration,
    slowest_render: Duration,
}

impl Surface {
    fn cancel_timers(&mut self, handle: &LoopHandle<'static, Lumen>) {
        self.timer.cancel(handle);
        self.vrr_transition_timer.cancel(handle);
        self.vrr_redraw_timer.cancel(handle);
        self.vrr_transition = vrr::Transition::default();
        self.driver_commit_pending = false;
        self.last_render = None;
        self.last_vblank = None;
    }
}

pub struct UdevData {
    session: LibSeatSession,
    pub renderer: GlesRenderer,
    node: DrmNode,
    render_node: DrmNode,
    drm: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    scanner: DrmScanner,
    surfaces: HashMap<crtc::Handle, Surface>,
    pub keyboards: Vec<smithay::reexports::input::Device>,
    /// All input devices, so Settings can reconfigure them live.
    pub devices: Vec<smithay::reexports::input::Device>,
    libinput: Libinput,
    /// Outputs to rebuild after an HDR toggle.
    pending_rebuild: Vec<crtc::Handle>,
    /// wl_output globals kept alive while their output is being rebuilt.
    global_stash: HashMap<String, Option<GlobalId>>,
}

impl UdevData {
    pub fn seat_name(&self) -> String {
        self.session.seat()
    }

    pub fn gpu_name(&self) -> String {
        let sys = format!("/sys/dev/char/{}:{}/device", self.node.major(), self.node.minor());
        let read = |f: &str| std::fs::read_to_string(format!("{sys}/{f}")).unwrap_or_default().trim().to_string();
        let driver = std::fs::read_link(format!("{sys}/driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        format!("{} {} ({driver})", read("vendor"), read("device"))
    }

    pub fn change_vt(&mut self, vt: i32) {
        if let Err(err) = self.session.change_vt(vt) {
            warn!(vt, "VT switch failed: {err}");
        }
    }

    pub fn early_import(&mut self, surface: &WlSurface) {
        // Importing on commit spreads texture uploads out instead of doing them
        // all in the frame.
        let _ = smithay::backend::renderer::utils::import_surface_tree(&mut self.renderer, surface);
    }

    pub fn set_hdr(&mut self, output: &Output, on: bool) {
        let st = ostate(output);
        st.hdr_enabled.set(on);
        // The output is rebuilt on the next idle so it picks up new formats and
        // connector properties.
        if let Some((crtc, _)) = self.surfaces.iter().find(|(_, s)| &s.output == output) {
            let crtc = *crtc;
            if let Some(surface) = self.surfaces.get_mut(&crtc) {
                surface.redraw_needed = true;
            }
            self.pending_rebuild.push(crtc);
        }
    }
}

pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<Lumen> = EventLoop::try_new()?;
    let display: Display<Lumen> = Display::new()?;
    let (session, notifier) = LibSeatSession::new().map_err(|e| format!("no session (run from a TTY): {e}"))?;
    let seat = session.seat();

    let primary = primary_gpu(&seat)?
        .and_then(|p| DrmNode::from_path(p).ok())
        .or_else(|| {
            all_gpus(&seat)
                .ok()?
                .into_iter()
                .find_map(|p| DrmNode::from_path(p).ok())
        })
        .ok_or("no GPU found")?;
    let primary = primary.node_with_type(NodeType::Primary).and_then(Result::ok).unwrap_or(primary);
    info!(%primary, "using GPU");

    let path = primary.dev_path().ok_or("GPU has no device path")?;
    let mut session = session;
    let fd = session.open(
        &path,
        OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
    )?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm, drm_notifier) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd.clone())?;
    let egl = unsafe { EGLDisplay::new(gbm.clone())? };
    let render_node = EGLDevice::device_for_display(&egl)
        .ok()
        .and_then(|d| d.try_get_render_node().ok().flatten())
        .unwrap_or(primary);
    let context = EGLContext::new(&egl)?;
    let renderer = unsafe { GlesRenderer::new(context)? };

    let mut libinput = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput
        .udev_assign_seat(&seat)
        .map_err(|_| "failed to assign libinput seat")?;

    let data = UdevData {
        session,
        renderer,
        node: primary,
        render_node,
        drm,
        gbm,
        scanner: DrmScanner::new(),
        surfaces: HashMap::new(),
        keyboards: Vec::new(),
        devices: Vec::new(),
        libinput: libinput.clone(),
        pending_rebuild: Vec::new(),
        global_stash: HashMap::new(),
    };
    let mut state = Lumen::new(display, event_loop.handle(), event_loop.get_signal(), Backend::Udev(data), config);

    // dmabuf + explicit sync.
    {
        let Backend::Udev(u) = &mut state.backend else { unreachable!() };
        let formats = u.renderer.dmabuf_formats();
        let feedback = DmabufFeedbackBuilder::new(u.render_node.dev_id(), formats).build()?;
        let global = state
            .dmabuf_state
            .create_global_with_default_feedback::<Lumen>(&state.display_handle, &feedback);
        state.dmabuf_global = Some(global);
        state.shm_state.update_formats(u.renderer.shm_formats());
        let fd = u.drm.device_fd().clone();
        if supports_syncobj_eventfd(&fd) {
            state.syncobj_state = Some(DrmSyncobjState::new::<Lumen>(&state.display_handle, fd));
            info!("explicit sync enabled");
        }
    }

    let handle = event_loop.handle();
    handle.insert_source(drm_notifier, move |event, meta, state| match event {
        DrmEvent::VBlank(crtc) => frame_finished(state, crtc, meta),
        DrmEvent::Error(err) => error!("DRM error: {err}"),
    })?;

    handle.insert_source(LibinputInputBackend::new(libinput.clone()), |mut event, _, state| {
        if let InputEvent::DeviceAdded { device } = &mut event {
            configure_device(device, &state.config.input);
            if let Backend::Udev(u) = &mut state.backend {
                u.devices.push(device.clone());
                if device.has_capability(DeviceCapability::Keyboard) {
                    u.keyboards.push(device.clone());
                }
            }
        } else if let InputEvent::DeviceRemoved { device } = &event
            && let Backend::Udev(u) = &mut state.backend
        {
            u.keyboards.retain(|d| d != device);
            u.devices.retain(|d| d != device);
        }
        state.process_input_event(event);
    })?;

    handle.insert_source(notifier, |event, _, state| match event {
        SessionEvent::PauseSession => {
            info!("session paused");
            let Backend::Udev(u) = &mut state.backend else { return };
            u.libinput.suspend();
            u.drm.pause();
            for s in u.surfaces.values_mut() {
                s.cancel_timers(&state.loop_handle);
                s.redraw = RedrawState::Idle;
            }
        }
        SessionEvent::ActivateSession => {
            info!("session resumed");
            let Backend::Udev(u) = &mut state.backend else { return };
            if u.libinput.resume().is_err() {
                warn!("failed to resume libinput");
            }
            if let Err(err) = u.drm.activate(false) {
                error!("failed to reactivate DRM: {err}");
            }
            for s in u.surfaces.values_mut() {
                s.cancel_timers(&state.loop_handle);
                let _ = s.compositor.reset_state();
                s.redraw = RedrawState::Idle;
            }
            scan_connectors(state);
            state.queue_redraw_all();
        }
    })?;

    let udev = UdevBackend::new(&seat)?;
    handle.insert_source(udev, move |event, _, state| match event {
        UdevEvent::Changed { device_id } | UdevEvent::Added { device_id, .. } => {
            let Backend::Udev(u) = &state.backend else { return };
            if device_id == u.node.dev_id() {
                scan_connectors(state);
            }
        }
        UdevEvent::Removed { device_id } => {
            let Backend::Udev(u) = &state.backend else { return };
            if device_id == u.node.dev_id() {
                warn!("session GPU removed; keeping clients alive for display recovery");
            }
        }
    })?;

    scan_connectors(&mut state);
    // Hotplug notifications can be missed, and a display may report connected
    // before EDID/modes or its DRM surface are ready. The scanner consumes the
    // transition even if setup fails, so reconcile missing surfaces as well.
    handle.insert_source(Timer::from_duration(Duration::from_secs(2)), |_, _, state| {
        scan_connectors(state);
        TimeoutAction::ToDuration(Duration::from_secs(2))
    })?;
    crate::startup(&mut state);

    event_loop.run(None, &mut state, |state| {
        rebuild_pending(state);
        state.refresh();
        if state.ui.tick() {
            state.queue_redraw_all();
        }
    })?;
    Ok(())
}

pub fn configure_device(device: &mut smithay::reexports::input::Device, cfg: &crate::config::Input) {
    if device.config_tap_finger_count() > 0 {
        let _ = device.config_tap_set_enabled(cfg.tap_to_click);
    }
    if device.config_scroll_has_natural_scroll() {
        let _ = device.config_scroll_set_natural_scroll_enabled(cfg.natural_scroll);
    }
    if device.config_accel_is_available() {
        let _ = device.config_accel_set_speed(cfg.pointer_accel.clamp(-1.0, 1.0));
        let profile = if cfg.accel_profile == "adaptive" {
            AccelProfile::Adaptive
        } else {
            AccelProfile::Flat
        };
        let _ = device.config_accel_set_profile(profile);
    }
}

fn scan_connectors(state: &mut Lumen) {
    let events: Vec<DrmScanEvent> = {
        let Backend::Udev(u) = &mut state.backend else { return };
        if !u.session.is_active() { return; }
        match u.scanner.scan_connectors(&u.drm) {
            Ok(r) => r.into_iter().collect(),
            Err(err) => {
                warn!("connector scan failed: {err}");
                return;
            }
        }
    };
    for event in events {
        match event {
            DrmScanEvent::Disconnected {
                connector,
                crtc,
            } => connector_disconnected(state, connector_name(&connector), crtc),
            DrmScanEvent::Changed { crtc: Some(crtc), .. } => {
                if let Backend::Udev(u) = &mut state.backend
                    && u.surfaces.contains_key(&crtc)
                    && !u.pending_rebuild.contains(&crtc)
                {
                    u.pending_rebuild.push(crtc);
                }
            }
            _ => {}
        }
    }
    // Unknown connector states and reassigned CRTCs do not necessarily produce
    // a Disconnected event. Release stale surfaces before attempting new ones.
    let stale: Vec<_> = {
        let Backend::Udev(u) = &state.backend else { return };
        let mut stale: Vec<_> = u.surfaces.iter().filter(|(crtc, surface)| {
            u.scanner.connectors().get(&surface.connector).is_none_or(|info|
                info.state() != connector::State::Connected
                || u.scanner.crtc_for_connector(&surface.connector) != Some(**crtc))
        }).map(|(&crtc, surface)| (surface.output.name(), Some(crtc))).collect();
        stale.extend(u.global_stash.keys().filter(|name| !u.scanner.connectors().values()
            .any(|info| info.state() == connector::State::Connected && connector_name(info) == **name))
            .map(|name| (name.clone(), None)));
        stale
    };
    for (name, crtc) in stale { connector_disconnected(state, name, crtc); }
    let missing: Vec<_> = {
        let Backend::Udev(u) = &state.backend else { return };
        u.scanner.crtcs()
            .filter(|(connector, crtc)| connector.state() == connector::State::Connected
                && !u.surfaces.contains_key(crtc))
            .map(|(connector, crtc)| (connector.clone(), crtc))
            .collect()
    };
    for (connector, crtc) in missing {
        connector_connected(state, connector, crtc);
    }
    let Backend::Udev(u) = &mut state.backend else { return };
    let mut redraw = Vec::new();
    for (&crtc, surface) in &u.surfaces {
        // A disappearing link may never complete its final pageflip. Rebuild
        // that surface instead of leaving it stuck waiting for a lost vblank.
        if surface.redraw == RedrawState::WaitingVBlank
            && surface.last_render.is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
            && !u.pending_rebuild.contains(&crtc)
        {
            warn!(output = surface.output.name(), "pageflip stalled; rebuilding output");
            u.pending_rebuild.push(crtc);
        } else if surface.redraw == RedrawState::Idle && surface.redraw_needed {
            redraw.push(surface.output.clone());
        }
    }
    for output in redraw { state.queue_redraw(&output); }
}

fn read_edid(drm: &DrmDevice, conn: connector::Handle) -> Option<EdidInfo> {
    let props = drm.get_properties(conn).ok()?;
    let (handles, values) = props.as_props_and_values();
    for (&h, &v) in handles.iter().zip(values) {
        let info = drm.get_property(h).ok()?;
        if info.name().to_str() == Ok("EDID") && v != 0 {
            let blob = drm.get_property_blob(v).ok()?;
            return crate::edid::parse(&blob);
        }
    }
    None
}

fn connector_name(connector: &connector::Info) -> String {
    format!("{}-{}", connector.interface().as_str(), connector.interface_id())
}

/// The preferred resolution at its highest refresh rate, unless configured.
fn pick_mode(connector: &connector::Info, wanted: Option<(u16, u16, Option<f64>)>) -> Option<smithay::reexports::drm::control::Mode> {
    let modes = connector.modes();
    if let Some((w, h, hz)) = wanted {
        let candidates = modes.iter().filter(|m| m.size() == (w, h));
        let best = match hz {
            Some(hz) => candidates.min_by(|a, b| {
                (WlMode::from(**a).refresh as f64 / 1000.0 - hz)
                    .abs()
                    .total_cmp(&(WlMode::from(**b).refresh as f64 / 1000.0 - hz).abs())
            }),
            None => candidates.max_by_key(|m| WlMode::from(**m).refresh),
        };
        if let Some(m) = best {
            return Some(*m);
        }
        warn!(?wanted, "configured mode not available, using preferred");
    }
    let preferred = modes
        .iter()
        .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
        .or_else(|| modes.first())?;
    modes
        .iter()
        .filter(|m| m.size() == preferred.size())
        .max_by_key(|m| WlMode::from(**m).refresh)
        .copied()
}

fn auto_scale(edid: &EdidInfo, size: (u16, u16)) -> f64 {
    let (w_mm, _) = edid.size_mm;
    if w_mm == 0 {
        return 1.0;
    }
    let ppi = size.0 as f64 / (w_mm as f64 / 25.4);
    match ppi {
        p if p >= 190.0 => 2.0,
        p if p >= 150.0 => 1.5,
        p if p >= 120.0 => 1.25,
        _ => 1.0,
    }
}

fn connector_connected(state: &mut Lumen, connector: connector::Info, crtc: crtc::Handle) {
    let name = connector_name(&connector);
    let display_cfg = state.config.display(&name);
    if !display_cfg.enabled {
        info!(name, "output disabled in config");
        return;
    }
    let Backend::Udev(u) = &mut state.backend else { return };
    let edid = read_edid(&u.drm, connector.handle()).unwrap_or_default();
    let Some(drm_mode) = pick_mode(&connector, display_cfg.parsed_mode()) else {
        warn!(name, "connector has no modes");
        return;
    };
    let wl_mode = WlMode::from(drm_mode);
    info!(
        name,
        make = edid.make,
        model = edid.model,
        mode = ?drm_mode.size(),
        refresh = wl_mode.refresh as f64 / 1000.0,
        "connecting output"
    );

    // Output object (reused across HDR rebuilds).
    let existing = state.outputs.iter().find(|o| o.name() == name).cloned();
    let output = existing.clone().unwrap_or_else(|| {
        let (w, h) = connector.size().unwrap_or(edid.size_mm);
        let output = Output::new(
            name.clone(),
            PhysicalProperties {
                size: (w as i32, h as i32).into(),
                subpixel: connector.subpixel().into(),
                make: edid.make.clone(),
                model: edid.model.clone(),
                serial_number: edid.serial.clone(),
            },
        );
        output.user_data().insert_if_missing(|| OutputState::new(&name, &state.config));
        output
    });
    let st = ostate(&output);
    let hdr_capable = crate::hdr::connector_supports_hdr(&u.drm, connector.handle())
        && edid.hdr.is_some_and(|h| h.pq);
    st.hdr_capable.set(hdr_capable);
    if existing.is_none() {
        st.hdr_enabled.set(display_cfg.hdr && hdr_capable);
        if let Some(h) = edid.hdr {
            if display_cfg.peak_nits.is_none()
                && let Some(max) = h.max_nits
            {
                st.peak_nits.set(max);
            }
            if let Some(min) = h.min_nits {
                st.min_nits.set(min.max(0.0001));
            }
        }
    }
    let hdr_on = st.hdr_enabled.get();

    // Connector colour state must be set before the CRTC is (re)programmed.
    let meta = hdr_on.then(|| HdrMeta {
        max_nits: st.peak_nits.get(),
        max_fall_nits: edid
            .hdr
            .and_then(|h| h.max_fall_nits)
            .unwrap_or(st.peak_nits.get() * 0.6),
        min_nits: st.min_nits.get(),
    });
    if (hdr_capable || hdr_on) && crate::hdr::set_connector_hdr(&u.drm, connector.handle(), meta).is_err() && hdr_on {
        st.hdr_enabled.set(false);
    }
    let hdr_on = st.hdr_enabled.get();

    let surface = match u.drm.create_surface(crtc, drm_mode, &[connector.handle()]) {
        Ok(s) => s,
        Err(err) => {
            warn!(name, "failed to create DRM surface: {err}");
            return;
        }
    };
    let allocator = GbmAllocator::new(u.gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
    let exporter = GbmFramebufferExporter::new(u.gbm.clone(), NodeFilter::from(Some(u.render_node)));
    let formats = if hdr_on { HDR_FORMATS } else { SDR_FORMATS };
    let render_formats = u.renderer.egl_context().dmabuf_render_formats().clone();

    let scale = if display_cfg.scale > 0.0 {
        display_cfg.scale
    } else {
        auto_scale(&edid, drm_mode.size())
    };
    if existing.is_none() {
        let x = state
            .outputs
            .iter()
            .filter_map(|o| state.workspaces[0].output_geometry(o))
            .map(|g| g.loc.x + g.size.w)
            .max()
            .unwrap_or(0);
        let pos = display_cfg.position.unwrap_or((x, 0));
        output.change_current_state(
            Some(wl_mode),
            Some(Transform::Normal),
            Some(Scale::Fractional(scale)),
            Some(pos.into()),
        );
    } else {
        output.change_current_state(Some(wl_mode), None, None, None);
    }
    output.set_preferred(wl_mode);

    let compositor = match DrmCompositor::new(
        &output,
        surface,
        None,
        allocator,
        exporter,
        formats.iter().copied(),
        render_formats,
        u.drm.cursor_size(),
        Some(u.gbm.clone()),
    ) {
        Ok(c) => c,
        Err(err) => {
            warn!(name, "failed to create DRM compositor: {err}");
            if hdr_on {
                // Fall back to SDR rather than leaving the screen dark.
                st.hdr_enabled.set(false);
                let _ = crate::hdr::set_connector_hdr(&u.drm, connector.handle(), None);
            }
            return;
        }
    };
    info!(name, format = ?compositor.format(), hdr = hdr_on, scale, "output ready");

    let vrr_capable = !matches!(
        compositor.vrr_supported(connector.handle()),
        Ok(smithay::backend::drm::VrrSupport::NotSupported) | Err(_)
    );
    st.vrr_capable.set(vrr_capable);
    st.vrr_active.set(false);

    let hdr = if hdr_on {
        let programs = match st.programs.borrow().clone() {
            Some(p) => Some(p),
            None => Programs::compile(&mut u.renderer)
                .inspect_err(|e| warn!("HDR shaders failed to compile: {e}"))
                .ok(),
        };
        if let Some(p) = &programs {
            st.programs.replace(Some(p.clone()));
        }
        programs.and_then(|p| {
            let size = drm_mode.size();
            HdrPipeline::new(&mut u.renderer, &p, (size.0 as i32, size.1 as i32).into(), scale)
                .inspect_err(|e| warn!("HDR buffer allocation failed: {e}"))
                .ok()
        })
    } else {
        None
    };
    if hdr_on && hdr.is_none() {
        st.hdr_enabled.set(false);
    }

    // On a rebuild the existing global is handed back by `rebuild_pending`.
    let global = u.global_stash.remove(&name).flatten().or_else(|| {
        existing.is_none().then(|| output.create_global::<Lumen>(&state.display_handle))
    });
    u.surfaces.insert(
        crtc,
        Surface {
            output: output.clone(),
            connector: connector.handle(),
            compositor,
            global,
            redraw: RedrawState::Idle,
            redraw_needed: true,
            hdr,
            edid,
            timer: vrr::OwnedTimer::default(),
            last_vblank: None,
            last_render: None,
            vrr_transition: vrr::Transition::default(),
            vrr_transition_timer: vrr::OwnedTimer::default(),
            vrr_redraw_timer: vrr::OwnedTimer::default(),
            driver_commit_pending: false,
            anim_run: None,
        },
    );

    if existing.is_none() {
        let pos = output.current_location();
        for space in &mut state.workspaces {
            space.map_output(&output, pos);
        }
        state.outputs.push(output.clone());
        // Start with the pointer in the middle of the first output.
        if state.outputs.len() == 1
            && let Some(geo) = state.output_geometry(&output)
        {
            state.pointer.set_location(geo.to_f64().loc + geo.size.to_f64().downscale(2.0).to_point());
        }
    }
    state.relayout_output(&output);
    state.ui.mark_dirty();
    state.queue_redraw(&output);
}

fn connector_disconnected(state: &mut Lumen, name: String, crtc: Option<crtc::Handle>) {
    state.finish_layout_grab();
    let Backend::Udev(u) = &mut state.backend else { return };
    let output = if let Some(mut surface) = crtc.and_then(|crtc| u.surfaces.remove(&crtc)) {
        surface.cancel_timers(&state.loop_handle);
        if let Some(global) = surface.global.take() {
            state.display_handle.remove_global::<Lumen>(global);
        }
        surface.output.clone()
    } else {
        // A failed HDR/mode rebuild can have an output and global but no surface.
        let Some(output) = state.outputs.iter().find(|o| o.name() == name).cloned() else { return };
        output
    };
    if let Some(global) = u.global_stash.remove(&name).flatten() {
        state.display_handle.remove_global::<Lumen>(global);
    }
    let windows = state.workspaces.iter().flat_map(|space| space.elements().cloned())
        .filter(|window| state.output_for_window(window).as_ref() == Some(&output)).collect();
    for space in &mut state.workspaces {
        space.unmap_output(&output);
    }
    state.outputs.retain(|o| o != &output);
    if let Some(fallback) = state.outputs.first().cloned() {
        state.relayout_windows(&fallback, windows);
    }
    // With no screens, retain the spaces and clients. The next connection
    // remaps the output and fits those same windows to its current work area.
    state.ui.set_snap_preview(None);
    state.recover_pointer();
    state.ui.mark_dirty();
    state.queue_redraw_all();
    info!(name = output.name(), "output disconnected");
}

/// Rebuilds outputs whose HDR state changed (needs new formats + a modeset).
fn rebuild_pending(state: &mut Lumen) {
    let pending = {
        let Backend::Udev(u) = &mut state.backend else { return };
        std::mem::take(&mut u.pending_rebuild)
    };
    for crtc in pending {
        let info = {
            let Backend::Udev(u) = &mut state.backend else { return };
            let Some(surface) = u.surfaces.get(&crtc) else { continue };
            let conn = surface.connector;
            u.scanner.connectors().get(&conn).cloned()
        };
        let Some(info) = info else { continue };
        {
            let Backend::Udev(u) = &mut state.backend else { return };
            if let Some(mut surface) = u.surfaces.remove(&crtc) {
                surface.cancel_timers(&state.loop_handle);
                // Keep the wl_output global alive across the rebuild.
                let global = surface.global.take();
                let output = surface.output.clone();
                drop(surface);
                u.global_stash.insert(output.name(), global);
            }
        }
        connector_connected(state, info, crtc);
    }
}

pub fn queue_redraw(state: &mut Lumen, output: &Output) {
    // The existing commit hint means fullscreen, not an application/game type.
    // It is broadcast to all outputs; never let it bypass desktop pacing on an
    // output without a visible fullscreen window of its own.
    let driver_commit = state.vrr_game_commit && state.fullscreen_window(output).is_some();
    let Backend::Udev(u) = &mut state.backend else { return };
    let Some(surface) = u.surfaces.values_mut().find(|s| &s.output == output) else { return };
    if surface.redraw == RedrawState::WaitingTimer {
        surface.timer.cancel(&state.loop_handle);
        surface.redraw = RedrawState::Idle;
    }
    surface.redraw_needed = true;
    surface.driver_commit_pending |= driver_commit;
    schedule_redraw(state, output);
}

/// Used both for new damage and damage accumulated during a pageflip. Otherwise
/// pageflip completion would bypass the non-game cadence and lose game priority.
fn schedule_redraw(state: &mut Lumen, output: &Output) {
    let Backend::Udev(u) = &mut state.backend else { return };
    if !u.session.is_active() {
        return;
    }
    let Some((&crtc, surface)) = u.surfaces.iter_mut().find(|(_, s)| &s.output == output) else { return };
    if surface.redraw != RedrawState::Idle || !surface.redraw_needed {
        return;
    }
    if let Some(deadline) = vrr::redraw_deadline(
        std::time::Instant::now(), surface.last_render,
        Lumen::frame_duration(output), surface.compositor.vrr_enabled(),
        surface.driver_commit_pending,
    ) {
        let result = surface.vrr_redraw_timer.schedule(&state.loop_handle, deadline, move |state| {
            if let Backend::Udev(u) = &mut state.backend
                && let Some(s) = u.surfaces.get_mut(&crtc)
                && s.redraw == RedrawState::Idle
                && s.redraw_needed
            {
                s.redraw = RedrawState::Queued;
                state.loop_handle.insert_idle(move |state| render(state, crtc));
            }
        });
        match result {
            Ok(()) => return,
            Err(err) => warn!("failed to schedule VRR redraw: {err}"),
        }
    }
    // A driver commit preempts the deadline; an expired/failed timer must not
    // strand damage. Cancellation invalidates the old callback as well.
    surface.vrr_redraw_timer.cancel(&state.loop_handle);
    surface.redraw = RedrawState::Queued;
    state.loop_handle.insert_idle(move |state| render(state, crtc));
}

fn render(state: &mut Lumen, crtc: crtc::Handle) {
    let output = {
        let Backend::Udev(u) = &mut state.backend else { return };
        let Some(surface) = u.surfaces.get_mut(&crtc) else { return };
        if !u.session.is_active() {
            surface.redraw = RedrawState::Idle;
            return;
        }
        if surface.redraw != RedrawState::Queued {
            return;
        }
        surface.redraw_needed = false;
        surface.driver_commit_pending = false;
        // This frame is shown at the next vblank (or right away with VRR).
        let now = std::time::Instant::now();
        surface.last_render = Some(now);
        let period = Lumen::frame_duration(&surface.output);
        let target = match surface.last_vblank {
            Some(vblank) if !surface.compositor.vrr_enabled() && now.duration_since(vblank) < period => vblank + period,
            _ => now,
        };
        crate::ui::begin_frame(target);
        surface.output.clone()
    };

    let frame_start = std::time::Instant::now();
    super::pre_repaint(state, &output, state.clock.now());
    let scene = crate::render::output_elements(state, &output);
    let scene_time = frame_start.elapsed();
    let fullscreen = state.fullscreen_window(&output).is_some();
    let st = ostate(&output);
    let (sdr_white, peak) = (st.sdr_white_nits.get(), st.peak_nits.get());

    let Backend::Udev(u) = &mut state.backend else { return };
    let Some(surface) = u.surfaces.get_mut(&crtc) else { return };

    // Always remains explicit, including on the desktop. Auto still follows
    // fullscreen visibility, independent of transient shell overlays.
    if st.vrr_capable.get() {
        let want = vrr::desired(st.vrr_mode.get(), fullscreen);
        let now = std::time::Instant::now();
        match surface.vrr_transition.deadline(surface.compositor.vrr_enabled(), want, now) {
            None => surface.vrr_transition_timer.cancel(&state.loop_handle),
            Some(deadline) if now >= deadline => {
                surface.vrr_transition_timer.cancel(&state.loop_handle);
                surface.vrr_transition = vrr::Transition::default();
                match surface.compositor.use_vrr(want) {
                    Ok(()) => info!(output = output.name(), vrr = want, "VRR changed"),
                    Err(err) => warn!("failed to change VRR: {err}"),
                }
            }
            Some(deadline) => {
                // One owned wakeup even if hundreds of frames arrive during
                // the hold. Re-evaluate policy on wakeup; never apply stale wishes.
                let output = output.clone();
                if let Err(err) = surface.vrr_transition_timer.schedule(&state.loop_handle, deadline, move |state| {
                    state.queue_redraw(&output);
                }) {
                    warn!("failed to schedule VRR transition: {err}");
                }
            }
        }
        st.vrr_active.set(surface.compositor.vrr_enabled());
    }

    let flags = FrameFlags::DEFAULT;
    let result = if let Some(hdr) = surface.hdr.as_mut() {
        match hdr.render(&mut u.renderer, &scene.elements, sdr_white, peak) {
            Ok((element, states)) => surface
                .compositor
                .render_frame(&mut u.renderer, &[element], [0.0, 0.0, 0.0, 1.0], flags)
                .map(|r| (r.is_empty, states))
                .map_err(|e| format!("{e:?}")),
            Err(err) => Err(format!("{err:?}")),
        }
    } else {
        surface
            .compositor
            .render_frame(&mut u.renderer, &scene.elements, [0.0, 0.0, 0.0, 1.0], flags)
            .map(|r| (r.is_empty, r.states))
            .map_err(|e| format!("{e:?}"))
    };

    let (is_empty, states) = match result {
        Ok(r) => r,
        Err(err) => {
            warn!("render failed: {err}");
            surface.redraw = RedrawState::Idle;
            surface.redraw_needed = true;
            let _ = surface.compositor.reset_state();
            return;
        }
    };

    if !is_empty {
        let feedback = super::take_presentation_feedback(state, &output, &states);
        let Backend::Udev(u) = &mut state.backend else { return };
        let Some(surface) = u.surfaces.get_mut(&crtc) else { return };
        match surface.compositor.queue_frame(Some(feedback)) {
            Ok(()) => surface.redraw = RedrawState::WaitingVBlank,
            Err(err) => {
                warn!("queue_frame failed: {err}");
                surface.redraw = RedrawState::Idle;
                surface.redraw_needed = true;
                let _ = surface.compositor.reset_state();
            }
        }
    } else {
        // Nothing changed: pace frame callbacks with a timer at the refresh rate.
        let deadline = std::time::Instant::now() + Lumen::frame_duration(&output);
        let result = surface.timer.schedule(&state.loop_handle, deadline, move |state| {
            let Backend::Udev(u) = &mut state.backend else { return };
            let Some(surface) = u.surfaces.get_mut(&crtc) else { return };
            surface.redraw = RedrawState::Idle;
            let output = surface.output.clone();
            schedule_redraw(state, &output);
        });
        surface.redraw = match result {
            Ok(()) => RedrawState::WaitingTimer,
            Err(err) => {
                warn!("failed to schedule frame callback: {err}");
                RedrawState::Idle
            }
        };
    }

    super::post_repaint(state, &output, state.clock.now().into(), &states);
    let total = frame_start.elapsed();
    if total > Duration::from_millis(4) {
        tracing::debug!(?scene_time, ?total, elements = scene.elements.len(), "slow frame");
    }
    // Animation smoothness report: how many frames missed a refresh.
    if let Backend::Udev(u) = &mut state.backend
        && let Some(surface) = u.surfaces.get_mut(&crtc)
    {
        let period = Lumen::frame_duration(&output);
        let now = std::time::Instant::now();
        match (&mut surface.anim_run, scene.animating) {
            (Some(run), true) => {
                let gap = now.duration_since(run.last);
                run.frames += 1;
                if gap > period.mul_f64(1.5) {
                    run.late += 1;
                }
                run.worst = run.worst.max(gap);
                run.slowest_render = run.slowest_render.max(total);
                run.last = now;
            }
            (None, true) => {
                surface.anim_run = Some(AnimRun { last: now, frames: 1, late: 0, worst: Duration::ZERO, slowest_render: total });
            }
            (Some(_), false) => {
                if let Some(run) = surface.anim_run.take()
                    && run.frames > 3
                {
                    info!(
                        frames = run.frames,
                        late = run.late,
                        worst_gap = ?run.worst,
                        slowest_render = ?run.slowest_render,
                        vrr = surface.compositor.vrr_enabled(),
                        "animation pacing"
                    );
                }
            }
            (None, false) => {}
        }
    }
    if scene.animating {
        state.queue_redraw(&output);
    }
}

fn frame_finished(state: &mut Lumen, crtc: crtc::Handle, meta: &mut Option<DrmEventMetadata>) {
    let Backend::Udev(u) = &mut state.backend else { return };
    let Some(surface) = u.surfaces.get_mut(&crtc) else { return };
    let output = surface.output.clone();
    let vrr = surface.compositor.vrr_enabled();

    let (time, flags) = match meta.as_ref().map(|m| m.time) {
        Some(DrmEventTime::Monotonic(t)) if !t.is_zero() => (
            t.into(),
            wp_presentation_feedback::Kind::Vsync
                | wp_presentation_feedback::Kind::HwClock
                | wp_presentation_feedback::Kind::HwCompletion,
        ),
        _ => (state.clock.now(), wp_presentation_feedback::Kind::Vsync),
    };
    let seq = meta.as_ref().map(|m| m.sequence).unwrap_or(0) as u64;

    match surface.compositor.frame_submitted() {
        Ok(Some(Some(mut feedback))) => {
            let frame = Lumen::frame_duration(&output);
            let refresh = if vrr { Refresh::Variable(frame) } else { Refresh::Fixed(frame) };
            feedback.presented(time, refresh, seq, flags);
        }
        Ok(_) => {}
        Err(err) => warn!("frame_submitted: {err}"),
    }

    surface.last_vblank = Some(std::time::Instant::now());
    surface.redraw = RedrawState::Idle;
    schedule_redraw(state, &output);
}
