//! Applies changes made in Lumen Settings to the running session and saves them.

use smithay::output::{Output, Scale};

use crate::{
    config::VrrMode,
    state::{Lumen, ostate},
    ui::settings::{ACCENTS, AudioView, AudioDeviceView, ChoiceId, SCALES, SCHEMES, SDR_RANGE, SetHit, SettingsView, SliderId, ToggleId},
};

impl Lumen {
    fn settings_output(&self) -> Option<Output> {
        self.output_under(self.pointer.current_location())
    }

    pub fn settings_view(&self, output: &Output) -> SettingsView {
        let st = ostate(output);
        let scale = output.current_scale().fractional_scale();
        let scale_index = SCALES
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - scale).abs().total_cmp(&(b.1 - scale).abs()))
            .map(|(i, _)| i)
            .unwrap_or(0);
        let mode = output
            .current_mode()
            .map(|m| format!("{}×{} @ {:.0} Hz", m.size.w, m.size.h, m.refresh as f64 / 1000.0))
            .unwrap_or_default();
        let props = output.physical_properties();
        let a = &self.config.appearance;
        let accent = a
            .accent
            .as_deref()
            .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
            .and_then(|v| ACCENTS.iter().position(|x| *x == Some(v)))
            .unwrap_or(0);
        SettingsView {
            output_name: output.name(),
            output_desc: format!("{} {}", props.make, props.model).trim().to_string(),
            mode,
            scale_index,
            hdr_capable: st.hdr_capable.get(),
            hdr_on: st.hdr_enabled.get(),
            sdr_white: st.sdr_white_nits.get().round() as i32,
            brightness: st.backlight.as_ref().map(|bl| {
                // While dragging, show the level we asked for, not sysfs lagging behind.
                let level = self.config.display.get(&output.name()).and_then(|d| d.brightness).or_else(|| bl.get());
                (level.unwrap_or(1.0) * 100.0).round() as i32
            }),
            vrr_capable: st.vrr_capable.get(),
            vrr_mode: match st.vrr_mode.get() {
                VrrMode::Auto => 0,
                VrrMode::On => 1,
                VrrMode::Off => 2,
            },
            vrr_active: st.vrr_active.get(),
            dark: a.dark,
            animations: a.animations,
            scheme: SCHEMES.iter().position(|(id, _)| *id == a.scheme).unwrap_or(0),
            accent,
            wallpaper: a.wallpaper.clone(),
            natural_scroll: self.config.input.natural_scroll,
            tap_to_click: self.config.input.tap_to_click,
            accel: (self.config.input.pointer_accel * 100.0).round() as i32,
            accel_flat: self.config.input.accel_profile != "adaptive",
            scroll_speed: (crate::input::scroll_speed(self.config.input.scroll_speed) * 10.0).round() as i32,
            gpu: self.backend.gpu_name(),
            audio: AudioView {
                output: self.ui.volume.map(|(v, muted)| AudioDeviceView {
                    name: self.ui.audio_output_name.clone(), volume: (v * 100.0).round() as u16, muted }),
                input: self.ui.microphone.map(|(v, muted)| AudioDeviceView {
                    name: self.ui.audio_input_name.clone(), volume: (v * 100.0).round() as u16, muted }),
                level: self.ui.microphone_level, monitor: self.ui.microphone_monitor,
            },
        }
    }

    fn display_config(&mut self, output: &Output) -> &mut crate::config::Display {
        self.config.display.entry(output.name()).or_default()
    }

    fn retheme(&mut self, wallpaper_changed: bool) {
        self.theme = if wallpaper_changed {
            crate::theme::Theme::new(&self.config.appearance)
        } else {
            self.theme.recolor(&self.config.appearance)
        };
        self.ui.set_theme(&self.theme);
        // Photo pixels survive a recolor, but the generated background uses
        // palette colours and must be rasterized again after accent/mode changes.
        if wallpaper_changed || self.theme.wallpaper.is_none() {
            self.wallpaper_generation += 1;
        }
        self.queue_redraw_all();
    }

    pub fn apply_setting(&mut self, hit: SetHit) {
        let Some(output) = self.settings_output() else {
            return;
        };
        match hit {
            SetHit::Close => self.ui.close_settings(),
            SetHit::OpenNetwork | SetHit::OpenBluetooth => {
                let command = if hit == SetHit::OpenNetwork { "lumen-network" } else { "lumen-bluetooth" };
                self.ui.close_settings();
                self.open_single_instance(command);
            }
            SetHit::Nav(page) => {
                if let Some(s) = &mut self.ui.settings {
                    s.page = page;
                }
            }
            SetHit::Card => {}
            SetHit::DefaultOpen(category) => {
                if let Some(s) = &mut self.ui.settings {
                    s.menu = if s.menu == Some(category) { None } else { Some(category) };
                }
            }
            SetHit::DefaultDismiss => {
                if let Some(s) = &mut self.ui.settings {
                    s.menu = None;
                }
            }
            SetHit::DefaultPick(category, option) => {
                let mut failed = false;
                if let Some(s) = &mut self.ui.settings {
                    s.menu = None;
                    if let Some(apps) = s.default_apps.get_mut(category)
                        && let Some(choice) = apps.options.get(option)
                    {
                        match crate::ui::default_apps::save(&crate::ui::default_apps::CATEGORIES[category], &choice.id) {
                            Ok(()) => apps.current = Some(option),
                            Err(error) => {
                                tracing::warn!("couldn't save default app: {error}");
                                failed = true;
                            }
                        }
                    }
                }
                if failed {
                    self.ui.show_osd(crate::ui::canvas::Symbol::Close, "Couldn't save default app", None);
                }
            }
            SetHit::Title => {
                let pos = self.pointer.current_location();
                if let Some(s) = &mut self.ui.settings {
                    s.moving = Some((pos, s.offset));
                }
            }
            SetHit::Toggle(ToggleId::OutputMute) => {
                if let Some((_, muted)) = self.ui.volume.as_mut() { *muted = !*muted; }
                if let Some(audio) = self.audio.as_mut() { audio.send(crate::audio::AudioCmd::ToggleMute); }
            }
            SetHit::Toggle(ToggleId::MicrophoneMute) => {
                if let Some((_, muted)) = self.ui.microphone.as_mut() { *muted = !*muted; }
                self.ui.microphone_level = 0;
                if let Some(audio) = self.audio.as_mut() { audio.send(crate::audio::AudioCmd::ToggleMicrophoneMute); }
            }
            SetHit::Toggle(ToggleId::Hdr) => {
                let on = !ostate(&output).hdr_enabled.get();
                self.backend.set_hdr(&output, on);
                self.display_config(&output).hdr = on;
                self.config.save();
            }
            SetHit::Toggle(ToggleId::Dark) => {
                self.config.appearance.dark = !self.config.appearance.dark;
                self.config.save();
                self.retheme(false);
            }
            SetHit::Toggle(ToggleId::Animations) => {
                self.config.appearance.animations = !self.config.appearance.animations;
                crate::ui::set_animations(self.config.appearance.animations);
                self.config.save();
            }
            SetHit::Toggle(ToggleId::NaturalScroll) => {
                self.config.input.natural_scroll = !self.config.input.natural_scroll;
                self.backend.reconfigure_inputs(&self.config.input);
                self.config.save();
            }
            SetHit::Toggle(ToggleId::TapToClick) => {
                self.config.input.tap_to_click = !self.config.input.tap_to_click;
                self.backend.reconfigure_inputs(&self.config.input);
                self.config.save();
            }
            SetHit::Choice(ChoiceId::Scale, i) => {
                let scale = SCALES[i];
                self.finish_layout_grab();
                output.change_current_state(None, None, Some(Scale::Fractional(scale)), None);
                self.display_config(&output).scale = scale;
                self.config.save();
                self.relayout_output(&output);
                // The wallpaper request key includes physical size; retain the
                // displayed buffer until the resized replacement is ready.
                // X11 apps pick up the new DPI when they next start.
                self.apply_xwayland_scale();
            }
            SetHit::Choice(ChoiceId::Vrr, i) => {
                let mode = [VrrMode::Auto, VrrMode::On, VrrMode::Off][i];
                ostate(&output).vrr_mode.set(mode);
                self.display_config(&output).vrr = mode;
                self.config.save();
            }
            SetHit::Choice(ChoiceId::Scheme, i) => {
                self.config.appearance.scheme = SCHEMES[i].0.to_string();
                self.config.save();
                self.retheme(false);
            }
            SetHit::Choice(ChoiceId::AccelProfile, i) => {
                self.config.input.accel_profile = if i == 0 { "flat" } else { "adaptive" }.into();
                self.backend.reconfigure_inputs(&self.config.input);
                self.config.save();
            }
            SetHit::Slider(id, value) => {
                self.set_slider(&output, id, value);
                if !matches!(id, SliderId::OutputVolume | SliderId::MicrophoneVolume) { self.config.save(); }
            }
            SetHit::Accent(i) => {
                self.config.appearance.accent = ACCENTS[i].map(|v| format!("#{v:06x}"));
                self.config.save();
                self.retheme(false);
            }
            SetHit::Wallpaper(i) => {
                let path = self
                    .ui
                    .settings
                    .as_ref()
                    .and_then(|s| s.wallpapers.get(i))
                    .map(|(p, _)| p.clone());
                if let Some(path) = path {
                    self.config.appearance.wallpaper = path;
                    self.config.save();
                    self.retheme(true);
                }
            }
        }
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    /// Updates a slider live (while dragging); saving happens on release.
    pub fn set_slider(&mut self, output: &Output, id: SliderId, value: f32) {
        match id {
            SliderId::OutputVolume => self.set_volume(value.clamp(0.0, 1.0), false),
            SliderId::MicrophoneVolume => {
                let value = (value.clamp(0.0, 1.0) * crate::audio::MIC_MAX * 100.0).round() / 100.0;
                let muted = self.ui.microphone.is_some_and(|(_, muted)| muted);
                self.ui.microphone = Some((value, muted && value <= 0.0));
                if let Some(audio) = self.audio.as_mut() { audio.send(crate::audio::AudioCmd::SetMicrophone(value)); }
            }
            SliderId::SdrWhite => {
                let nits = (SDR_RANGE.0 + value * (SDR_RANGE.1 - SDR_RANGE.0)).round();
                ostate(output).sdr_white_nits.set(nits);
                self.display_config(output).sdr_white_nits = nits;
            }
            SliderId::Brightness => {
                let level = (value.clamp(crate::backlight::MIN, 1.0) * 100.0).round() / 100.0;
                if let Some(bl) = ostate(output).backlight.as_ref() {
                    bl.set(level);
                    self.display_config(output).brightness = Some(level);
                }
            }
            SliderId::ScrollSpeed => {
                let (lo, hi) = crate::input::SCROLL_SPEED;
                // Tenths, so the label reads cleanly.
                self.config.input.scroll_speed = ((lo + value as f64 * (hi - lo)) * 10.0).round() / 10.0;
            }
            SliderId::PointerAccel => {
                let accel = ((value * 2.0 - 1.0) * 100.0).round() / 100.0;
                self.config.input.pointer_accel = accel as f64;
                self.backend.reconfigure_inputs(&self.config.input);
            }
        }
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }
}
