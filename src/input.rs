//! Input routing: keybindings, the shell UI, title bars and client focus.

/// Settings-style apps where a second window would only duplicate the first.
const SINGLE_INSTANCE_APPS: [&str; 2] = ["lumen-network", "lumen-bluetooth"];
/// How long a started app has to show a window before another click may start it again.
const SINGLE_LAUNCH_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Steam ignores being started again with no arguments while it runs closed to
/// its tray, so ask for its window. This also starts Steam if it isn't running.
fn launch_command(app_id: &str, exec: &str) -> String {
    if app_id.eq_ignore_ascii_case("steam") && !exec.contains(' ') {
        format!("{exec} steam://open/main")
    } else {
        exec.to_string()
    }
}

#[cfg(test)]
mod launch_tests {
    use super::launch_command;

    #[test]
    fn steam_asks_for_its_window_and_nothing_else_changes() {
        assert_eq!(launch_command("steam", "/usr/bin/steam"), "/usr/bin/steam steam://open/main");
        assert_eq!(launch_command("Game", "steam steam://rungameid/70"), "steam steam://rungameid/70");
        assert_eq!(launch_command("steam", "steam steam://store"), "steam steam://store");
        assert_eq!(launch_command("firefox", "/usr/lib/firefox/firefox"), "/usr/lib/firefox/firefox");
    }
}

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, GestureBeginEvent, GestureEndEvent,
        GesturePinchUpdateEvent as _, GestureSwipeUpdateEvent as _, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, InputTime, Keycode, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    desktop::{Window, WindowSurfaceType, layer_map_for_output},
    input::{
        keyboard::{FilterResult, Keysym, ModifiersState},
        pointer::{
            AxisFrame, ButtonEvent, CursorImageStatus, GestureHoldBeginEvent, GestureHoldEndEvent,
            GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
            GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent, RelativeMotionEvent,
        },
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::{
        keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitorSeat,
        pointer_constraints::{PointerConstraint, with_pointer_constraint},
        seat::WaylandFocus,
        shell::wlr_layer::{KeyboardInteractivity, Layer},
    },
};
use tracing::{info, warn};

use crate::{
    focus::{KeyboardFocusTarget, PointerFocusTarget},
    shell::{TITLEBAR, grabs::ResizeEdge, is_managed, titlebar_height},
    state::{Lumen, WindowMode, ostate, wstate},
    ui::{
        Hit, PowerAction, RailItem, Switcher,
        canvas::Symbol,
        overlays::TitleButton,
    },
};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

#[derive(Debug, Clone)]
pub enum Action {
    Quit,
    VtSwitch(i32),
    Spawn(String),
    ToggleLauncher,
    Close,
    ToggleFullscreen,
    ToggleMaximize,
    TileLeft,
    TileRight,
    Minimize,
    Workspace(usize),
    MoveToWorkspace(usize),
    WorkspaceRelative(i32),
    SwitcherNext,
    SwitcherPrev,
    ToggleHdr,
    CycleVrr,
    Volume(i32),
    /// Built-in panel brightness step, in percent.
    Brightness(i32),
    Mute,
    Screenshot,
    ScreenshotArea,
    ScreenshotWindow,
    StopRecording,
    PowerMenu,
    Settings,
}

/// What lies under the pointer.
enum Under {
    Surface(PointerFocusTarget, Point<f64, Logical>),
    Titlebar(Window, Point<f64, Logical>),
    Resize(Window, ResizeEdge),
    Ui(Hit),
    Nothing,
}

impl Lumen {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        // Selection owns the seat; gestures must not reach a client behind it.
        if self.screenshot_active() && !matches!(&event,
            InputEvent::Keyboard { .. } | InputEvent::PointerMotion { .. }
            | InputEvent::PointerMotionAbsolute { .. } | InputEvent::PointerButton { .. }
            | InputEvent::PointerAxis { .. }) { return; }
        match event {
            InputEvent::Keyboard { event } => self.on_key::<I>(event),
            InputEvent::PointerMotion { event } => self.on_pointer_move::<I>(event),
            InputEvent::PointerMotionAbsolute { event } => self.on_pointer_move_absolute::<I>(event),
            InputEvent::PointerButton { event } => self.on_pointer_button::<I>(event),
            InputEvent::PointerAxis { event } => self.on_pointer_axis::<I>(event),
            InputEvent::GestureSwipeBegin { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_swipe_begin(
                    self,
                    &GestureSwipeBeginEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time(),
                        fingers: event.fingers(),
                    },
                );
            }
            InputEvent::GestureSwipeUpdate { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_swipe_update(
                    self,
                    &GestureSwipeUpdateEvent {
                        time: event.time(),
                        delta: event.delta(),
                    },
                );
            }
            InputEvent::GestureSwipeEnd { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_swipe_end(
                    self,
                    &GestureSwipeEndEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time(),
                        cancelled: event.cancelled(),
                    },
                );
            }
            InputEvent::GesturePinchBegin { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_pinch_begin(
                    self,
                    &GesturePinchBeginEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time(),
                        fingers: event.fingers(),
                    },
                );
            }
            InputEvent::GesturePinchUpdate { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_pinch_update(
                    self,
                    &GesturePinchUpdateEvent {
                        time: event.time(),
                        delta: event.delta(),
                        scale: event.scale(),
                        rotation: event.rotation(),
                    },
                );
            }
            InputEvent::GesturePinchEnd { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_pinch_end(
                    self,
                    &GesturePinchEndEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time(),
                        cancelled: event.cancelled(),
                    },
                );
            }
            InputEvent::GestureHoldBegin { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_hold_begin(
                    self,
                    &GestureHoldBeginEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time(),
                        fingers: event.fingers(),
                    },
                );
            }
            InputEvent::GestureHoldEnd { event } => {
                let pointer = self.pointer.clone();
                pointer.gesture_hold_end(
                    self,
                    &GestureHoldEndEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time(),
                        cancelled: event.cancelled(),
                    },
                );
            }
            _ => {}
        }
    }

    // ---- keyboard ---------------------------------------------------------

    fn on_key<I: InputBackend>(&mut self, event: I::KeyboardKeyEvent) {
        self.dispatch_keyboard(event.key_code(), event.state(), event.time());
    }

    /// Shared by backend events and the isolated nested keyboard regression.
    pub(crate) fn dispatch_keyboard(&mut self, keycode: Keycode, key_state: KeyState, time: InputTime) {
        let serial = SERIAL_COUNTER.next_serial();
        let inhibited = self
            .keyboard
            .current_focus()
            .and_then(|f| f.wl_surface().map(|s| s.into_owned()))
            .is_some_and(|s| {
                self.seat
                    .keyboard_shortcuts_inhibitor_for_surface(&s)
                    .is_some_and(|i| i.is_active())
            });
        let locked = self.locked;

        // Complete only after input has delivered a forwarded modifier release
        // to the old focus. A live Xwayland grab otherwise restores that focus
        // during input_forward, and changing focus here misroutes the release.
        let mut finish_switcher = false;
        let keyboard = self.keyboard.clone();
        let action = keyboard.input::<Option<Action>, _>(self, keycode, key_state, serial, time, |state, mods, handle| {
            let raw = keycode.raw();
            let sym = handle.modified_sym();
            let raw_sym = handle.raw_syms().first().copied().unwrap_or(sym);

            let emergency = key_state == KeyState::Pressed
                && ((mods.ctrl && mods.alt && raw_sym == Keysym::BackSpace) || vt_for(sym).is_some());
            if !emergency && state.screenshot_key(raw, raw_sym, key_state) {
                return FilterResult::Intercept(None);
            }

            match key_state {
                KeyState::Released => {
                    if state.suppressed_keys.contains(&raw) {
                        state.suppressed_keys.retain(|k| *k != raw);
                        if is_super(raw_sym) && state.ui.switcher.is_some() {
                            finish_switcher = !mods.logo;
                            return FilterResult::Intercept(None);
                        }
                        // Super released after a bare tap opens the launcher.
                        if is_super(raw_sym) && state.super_tap {
                            state.super_tap = false;
                            return FilterResult::Intercept(Some(Action::ToggleLauncher));
                        }
                        return FilterResult::Intercept(None);
                    }
                    let shift_switch = !crate::session::is_session()
                        && (raw_sym == Keysym::Shift_L || raw_sym == Keysym::Shift_R);
                    finish_switcher = state.ui.switcher.is_some()
                        && (((raw_sym == Keysym::Alt_L || raw_sym == Keysym::Alt_R) && !mods.alt)
                            || (is_super(raw_sym) && !mods.logo)
                            || (shift_switch && !mods.shift && !mods.alt && !mods.logo));
                    FilterResult::Forward
                }
                KeyState::Pressed => {
                    // Emergency exit and VT switching always work.
                    if mods.ctrl && mods.alt && raw_sym == Keysym::BackSpace {
                        state.suppressed_keys.push(raw);
                        return FilterResult::Intercept(Some(Action::Quit));
                    }
                    if let Some(vt) = vt_for(sym) {
                        state.suppressed_keys.push(raw);
                        return FilterResult::Intercept(Some(Action::VtSwitch(vt)));
                    }
                    if state.auth.is_some() {
                        state.suppressed_keys.push(raw);
                        match raw_sym {
                            Keysym::Return | Keysym::KP_Enter => state.auth_submit(),
                            Keysym::Escape => state.auth_cancel(),
                            _ => {
                                let text = handle.modified_sym().key_char().map(String::from);
                                if let Some(d) = state.auth.as_mut().filter(|d| !d.busy) {
                                    if raw_sym == Keysym::BackSpace {
                                        if mods.ctrl { d.password.clear() } else { d.password.pop(); }
                                    } else if let Some(text) = text
                                        && !mods.ctrl
                                        && !mods.logo
                                        && !text.chars().any(char::is_control)
                                    {
                                        d.password.push_str(&text);
                                        d.error = None;
                                    }
                                }
                            }
                        }
                        return FilterResult::Intercept(None);
                    }
                    if let Some(g) = state.greeter.as_mut() {
                        state.suppressed_keys.push(raw);
                        match raw_sym {
                            Keysym::Return | Keysym::KP_Enter => g.submit(),
                            Keysym::BackSpace => g.backspace(mods.ctrl),
                            Keysym::Escape => g.clear(),
                            Keysym::Tab => g.cycle_user(1),
                            Keysym::ISO_Left_Tab => g.cycle_user(-1),
                            _ => {
                                if let Some(text) = handle.modified_sym().key_char().map(String::from)
                                    && !mods.ctrl
                                    && !mods.logo
                                    && !text.chars().any(char::is_control)
                                {
                                    g.type_text(&text);
                                }
                            }
                        }
                        return FilterResult::Intercept(None);
                    }
                    if locked {
                        return FilterResult::Forward;
                    }
                    if is_super(raw_sym) {
                        state.super_tap = true;
                        state.suppressed_keys.push(raw);
                        return FilterResult::Intercept(None);
                    }
                    state.super_tap = false;

                    if state.ui.launcher.is_open() && !mods.logo {
                        state.suppressed_keys.push(raw);
                        let apps = std::mem::take(&mut state.ui.apps);
                        let result = state.ui.launcher.key(&apps, sym, mods, handle.modified_sym().key_char().map(String::from));
                        state.ui.apps = apps;
                        state.ui.mark_dirty();
                        return match result {
                            crate::ui::launcher::LauncherAction::Launch(app) => {
                                state.ui.launcher.close();
                                state.launch_app(&app);
                                FilterResult::Intercept(None)
                            }
                            crate::ui::launcher::LauncherAction::Close => FilterResult::Intercept(Some(Action::ToggleLauncher)),
                            crate::ui::launcher::LauncherAction::None => FilterResult::Intercept(None),
                        };
                    }
                    if state.ui.settings.is_some() && raw_sym == Keysym::Escape {
                        state.suppressed_keys.push(raw);
                        if !state.ui.close_settings_menu() {
                            state.ui.close_settings();
                        }
                        return FilterResult::Intercept(None);
                    }
                    if state.ui.power_menu.is_some() && raw_sym == Keysym::Escape {
                        state.suppressed_keys.push(raw);
                        state.ui.power_menu = None;
                        state.ui.mark_dirty();
                        return FilterResult::Intercept(None);
                    }

                    match allowed_binding(mods, raw_sym, &state.config, inhibited) {
                        Some(action) => {
                            state.suppressed_keys.push(raw);
                            FilterResult::Intercept(Some(action))
                        }
                        None => FilterResult::Forward,
                    }
                }
            }
        });

        if finish_switcher {
            self.finish_switcher();
        }
        if let Some(Some(action)) = action {
            self.do_action(action);
        }
        self.queue_redraw_all();
    }

    fn greeter_click(&mut self, pos: Point<f64, Logical>) {
        use crate::ui::greeter::GreetHit;
        let Some(geo) = self.output_under(pos).and_then(|o| self.output_geometry(&o)) else { return };
        let Some(g) = self.greeter.as_mut() else { return };
        match self.ui.greeter_hit(g, geo, pos) {
            Some(GreetHit::Submit) => g.submit(),
            Some(GreetHit::Session) => g.cycle_session(),
            Some(GreetHit::User(i)) => {
                let delta = i as i32 - g.user as i32;
                g.cycle_user(delta);
            }
            Some(GreetHit::Restart) => crate::session::spawn("systemctl reboot"),
            Some(GreetHit::Power) => crate::session::spawn("systemctl poweroff"),
            Some(GreetHit::Field) | None => {}
        }
    }

    pub fn do_action(&mut self, action: Action) {
        let focused = self.focused_window();
        match action {
            Action::Quit => {
                info!("quit requested");
                self.loop_signal.stop();
            }
            Action::VtSwitch(vt) => self.backend.change_vt(vt),
            Action::Spawn(cmd) => crate::session::spawn(&cmd),
            Action::ToggleLauncher => {
                if self.ui.launcher.is_open() {
                    self.ui.launcher.close();
                } else {
                    self.ui.open_launcher();
                }
                self.ui.mark_dirty();
            }
            Action::Close => {
                if let Some(w) = focused {
                    self.close_window(&w);
                }
            }
            Action::ToggleFullscreen => {
                if let Some(w) = focused {
                    self.toggle_mode(&w, WindowMode::Fullscreen);
                }
            }
            Action::ToggleMaximize => {
                if let Some(w) = focused {
                    self.toggle_mode(&w, WindowMode::Maximized);
                }
            }
            Action::TileLeft => {
                if let Some(w) = focused {
                    self.toggle_mode(&w, WindowMode::TiledLeft);
                }
            }
            Action::TileRight => {
                if let Some(w) = focused {
                    self.toggle_mode(&w, WindowMode::TiledRight);
                }
            }
            Action::Minimize => {
                if let Some(w) = focused {
                    if wstate(&w).mode.get() != WindowMode::Floating {
                        self.set_window_mode(&w, WindowMode::Floating);
                    } else {
                        self.minimize_window(&w);
                    }
                }
            }
            Action::Workspace(i) => self.switch_workspace(i),
            Action::WorkspaceRelative(d) => {
                let n = self.workspaces.len() as i32;
                let next = (self.active_ws as i32 + d).clamp(0, n - 1) as usize;
                self.switch_workspace(next);
            }
            Action::MoveToWorkspace(i) => {
                if let Some(w) = focused {
                    self.move_window_to_workspace(&w, i);
                    self.switch_workspace(i);
                    self.focus_window(Some(&w));
                }
            }
            Action::SwitcherNext | Action::SwitcherPrev => {
                let forward = matches!(action, Action::SwitcherNext);
                match &mut self.ui.switcher {
                    Some(sw) => {
                        let n = sw.windows.len().max(1);
                        sw.index = if forward { (sw.index + 1) % n } else { (sw.index + n - 1) % n };
                    }
                    None => {
                        let windows = self.window_list();
                        if windows.len() > 1 {
                            let index = if forward { 1 } else { windows.len() - 1 };
                            self.ui.switcher = Some(Switcher { windows, index });
                        }
                    }
                }
                self.ui.mark_dirty();
            }
            Action::ToggleHdr => {
                let output = self.output_under(self.pointer.current_location());
                if let Some(output) = output {
                    let st = ostate(&output);
                    if !st.hdr_capable.get() {
                        self.ui.show_osd(Symbol::Hdr, "HDR not supported here", None);
                    } else {
                        let on = !st.hdr_enabled.get();
                        self.backend.set_hdr(&output, on);
                        let st = ostate(&output);
                        let text = if st.hdr_enabled.get() { "HDR on" } else { "HDR off" };
                        self.ui.show_osd(Symbol::Hdr, text, None);
                    }
                }
            }
            Action::CycleVrr => {
                let output = self.output_under(self.pointer.current_location());
                if let Some(output) = output {
                    let st = ostate(&output);
                    if !st.vrr_capable.get() {
                        self.ui.show_osd(Symbol::Vrr, "VRR not supported here", None);
                    } else {
                        let mode = st.vrr_mode.get().next();
                        st.vrr_mode.set(mode);
                        self.ui.show_osd(Symbol::Vrr, format!("VRR {}", mode.label()), None);
                    }
                }
            }
            Action::Volume(delta) => {
                // Show the new level now; PipeWire catches up on the audio thread.
                if let Some((v, _)) = self.ui.volume {
                    self.ui.volume = Some((((v * 100.0).round() + delta as f32).clamp(0.0, 100.0) / 100.0, false));
                }
                self.audio_send(crate::audio::AudioCmd::Step(delta));
                self.show_volume_osd();
            }
            Action::Brightness(delta) => self.step_brightness(delta),
            Action::Mute => {
                self.toggle_mute();
                self.show_volume_osd();
            }
            Action::StopRecording => self.stop_recording(),
            Action::Screenshot => {
                let output = self.output_under(self.pointer.current_location());
                if let Some(output) = output {
                    match crate::backend::screenshot(self, &output) {
                        Ok(path) => {
                            info!(?path, "screenshot saved");
                            self.ui.show_osd(Symbol::Apps, "Screenshot saved", None);
                        }
                        Err(err) => warn!("screenshot failed: {err}"),
                    }
                }
            }
            Action::ScreenshotArea => {
                let started = crate::backend::new_screenshot_path()
                    .and_then(|path| self.start_screenshot(&path, "selection"));
                if let Err(err) = started {
                    warn!("area screenshot failed: {err}");
                }
            }
            Action::ScreenshotWindow => {
                let window = self.focused_window().filter(|w| {
                    !self.locked && self.greeter.is_none() && self.auth.is_none()
                        && !crate::screenshot::is_tool(w) && crate::shell::is_managed(w)
                });
                let Some(window) = window else {
                    self.ui.show_osd(Symbol::Apps, "No active window to capture", None);
                    return;
                };
                let saved = crate::backend::new_screenshot_path().and_then(|path| {
                    crate::backend::screenshot_window_to(self, &window, &path).map(|()| path)
                });
                match saved {
                    Ok(path) => {
                        info!(?path, "window screenshot saved");
                        self.ui.show_osd(Symbol::Apps, "Window screenshot saved", None);
                    }
                    Err(err) => warn!("window screenshot failed: {err}"),
                }
            }
            Action::PowerMenu => {
                self.toggle_power_menu();
            }
            Action::Settings => {
                if self.ui.settings.is_some() {
                    self.ui.close_settings();
                } else {
                    self.ui.open_settings(crate::ui::settings::Page::Display);
                }
            }
        }
        self.queue_redraw_all();
    }

    /// Reads the default sink's volume from PipeWire.
    fn refresh_volume(&mut self) {
        // The reply lands in `ui.volume` when the audio thread has it.
        self.audio_send(crate::audio::AudioCmd::Refresh);
    }

    fn audio_send(&mut self, cmd: crate::audio::AudioCmd) {
        if let Some(audio) = self.audio.as_mut() {
            audio.send(cmd);
        }
        self.ui.mark_dirty();
    }

    fn toggle_mute(&mut self) {
        if let Some((v, muted)) = self.ui.volume {
            self.ui.volume = Some((v, !muted));
        }
        self.audio_send(crate::audio::AudioCmd::ToggleMute);
    }

    /// Sets the volume; rate-limited while dragging so we don't flood PipeWire.
    pub fn set_volume(&mut self, v: f32, force: bool) {
        let v = (v * 100.0).round() / 100.0;
        let muted = self.ui.volume.is_some_and(|(_, m)| m);
        self.ui.volume = Some((v, muted && v <= 0.0));
        self.ui.mark_dirty();
        // The audio thread merges a drag or a fast scroll into few calls.
        let _ = force;
        self.audio_send(crate::audio::AudioCmd::Set(v));
    }

    /// Brightness keys: step the built-in panel (saved, like the Settings
    /// slider) and show the level.
    fn step_brightness(&mut self, delta: i32) {
        let output = self
            .outputs
            .iter()
            .find(|o| ostate(o).backlight.is_some())
            .cloned();
        let Some(output) = output else {
            self.ui.show_osd(Symbol::Brightness, "Brightness can't be changed here", None);
            return;
        };
        let Some(bl) = ostate(&output).backlight.clone() else { return };
        let current = bl.get().unwrap_or(1.0);
        let level = (((current * 100.0).round() + delta as f32) / 100.0).clamp(crate::backlight::MIN, 1.0);
        let level = (level * 100.0).round() / 100.0;
        bl.set(level);
        self.config.display.entry(output.name()).or_default().brightness = Some(level);
        self.config.save();
        self.ui.show_osd(Symbol::Brightness, format!("{}%", (level * 100.0).round() as i32), Some(level));
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    /// Volume keys and knob: show the level in the same pill as brightness.
    fn show_volume_osd(&mut self) {
        self.refresh_volume();
        self.ui.show_volume_osd();
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    fn toggle_power_menu(&mut self) {
        self.ui.launcher.close();
        self.ui.power_menu = match self.ui.power_menu {
            Some(_) => None,
            None => Some(std::time::Instant::now()),
        };
        self.ui.mark_dirty();
    }

    fn finish_switcher(&mut self) {
        if self.locked || self.auth.is_some() || self.greeter.is_some() || self.screenshot_active() {
            self.ui.switcher = None;
            self.ui.mark_dirty();
            return;
        }
        if let Some(sw) = self.ui.switcher.take()
            && let Some(window) = sw.windows.get(sw.index).cloned()
        {
            self.activate_window(&window);
        }
        self.ui.mark_dirty();
    }

    /// Brings up the open window of an app that only needs one, or starts it. Clicks
    /// made while it is still starting don't start it again.
    pub fn open_single_instance(&mut self, app_id: &str) {
        let open = self.window_list().into_iter()
            .find(|window| crate::handlers::xdg::window_app_id(window) == app_id);
        if let Some(window) = open {
            self.activate_window(&window);
            return;
        }
        let now = std::time::Instant::now();
        if self.single_launches.get(app_id).is_some_and(|started| now.duration_since(*started) < SINGLE_LAUNCH_WAIT) {
            return;
        }
        self.single_launches.insert(app_id.to_string(), now);
        let path = crate::config::lumen_binary(app_id).unwrap_or_else(|| app_id.to_string());
        crate::session::spawn(&path);
    }

    /// Steam leaves a minimized window as it is when asked to show it.
    fn unminimize_steam(&mut self) {
        let minimized: Vec<_> = self.minimized.iter().map(|(_, window)| window.clone())
            .filter(|window| crate::handlers::xdg::window_app_id(window).eq_ignore_ascii_case("steam"))
            .collect();
        for window in minimized {
            self.activate_window(&window);
        }
    }

    pub fn launch_app(&mut self, app: &crate::ui::apps::App) {
        if app.id.eq_ignore_ascii_case("steam") {
            self.unminimize_steam();
        }
        if SINGLE_INSTANCE_APPS.contains(&app.id.as_str()) {
            self.open_single_instance(&app.id);
            return;
        }
        match app.exec.as_str() {
            "lumen:lumen-settings" => {
                self.ui.open_settings(crate::ui::settings::Page::Display);
                return;
            }
            "lumen:lumen-terminal" => {
                crate::session::spawn(&self.config.terminal());
                return;
            }
            "lumen:lumen-files" => {
                crate::session::spawn(&self.config.files());
                return;
            }
            exec if exec.starts_with("lumen:") => {
                let bin = &exec["lumen:".len()..];
                let path = crate::config::lumen_binary(bin).unwrap_or_else(|| bin.to_string());
                crate::session::spawn(&path);
                return;
            }
            _ => {}
        }
        let cmd = if app.terminal {
            format!("{} -e {}", self.config.terminal(), app.exec)
        } else {
            launch_command(&app.id, &app.exec)
        };
        info!(app = app.name, cmd, "launching");
        crate::session::spawn(&cmd);
    }

    fn power_action(&mut self, action: PowerAction) {
        self.ui.power_menu = None;
        self.ui.mark_dirty();
        let systemctl = |verb: &str| crate::session::spawn(&format!("systemctl {verb}"));
        match action {
            PowerAction::Lock => {
                if let Some(locker) = crate::config::first_installed(&["swaylock", "hyprlock", "gtklock"]) {
                    crate::session::spawn(&locker);
                }
            }
            PowerAction::Suspend => systemctl("suspend"),
            PowerAction::Logout => self.loop_signal.stop(),
            PowerAction::Reboot => systemctl("reboot"),
            PowerAction::Shutdown => systemctl("poweroff"),
        }
    }

    // ---- pointer ----------------------------------------------------------

    fn under(&mut self, pos: Point<f64, Logical>) -> Under {
        let Some(output) = self.output_under(pos) else {
            return Under::Nothing;
        };
        let Some(out_geo) = self.output_geometry(&output) else {
            return Under::Nothing;
        };
        if self.locked {
            if let Some(lock) = ostate(&output).lock_surface.borrow().as_ref() {
                return Under::Surface(PointerFocusTarget::WlSurface(lock.wl_surface().clone()), out_geo.loc.to_f64());
            }
            return Under::Nothing;
        }

        let info = self.ui_info(&output);
        if let Some(hit) = self.ui.hit_test(out_geo, pos, &info) {
            return Under::Ui(hit);
        }
        if let Some((s, loc)) = self.layer_surface_under(&output, &[Layer::Overlay], pos) {
            return Under::Surface(PointerFocusTarget::WlSurface(s), loc);
        }
        if let Some(window) = self.fullscreen_window(&output) {
            if let Some(under) = self.window_surface_under(&window, pos) {
                return under;
            }
            return Under::Nothing;
        }
        if let Some((s, loc)) = self.layer_surface_under(&output, &[Layer::Top], pos) {
            return Under::Surface(PointerFocusTarget::WlSurface(s), loc);
        }
        let windows: Vec<Window> = self.space().elements().rev().cloned().collect();
        for window in windows {
            if let Some(frame) = self.frame_rect(&window)
                && is_managed(&window)
                && wstate(&window).mode.get() == WindowMode::Floating
                && frame.contains(pos.to_i32_round())
                && let edges = self.nearest_edges(&window, pos)
                && !edges.is_empty()
            {
                return Under::Resize(window.clone(), edges);
            }
            if let Some(frame) = self.titlebar_rect(&window)
                && frame.loc.y as f64 <= pos.y
                && pos.y < (frame.loc.y + TITLEBAR) as f64
                && frame.loc.x as f64 <= pos.x
                && pos.x < (frame.loc.x + frame.size.w) as f64
            {
                return Under::Titlebar(window.clone(), pos - frame.loc.to_f64());
            }
            if let Some(under) = self.window_surface_under(&window, pos) {
                return under;
            }
        }
        if let Some((s, loc)) = self.layer_surface_under(&output, &[Layer::Bottom, Layer::Background], pos) {
            return Under::Surface(PointerFocusTarget::WlSurface(s), loc);
        }
        Under::Nothing
    }

    fn window_surface_under(&self, window: &Window, pos: Point<f64, Logical>) -> Option<Under> {
        let loc = self.space().element_location(window)?;
        let render_loc = loc - window.geometry().loc;
        let (surface, surface_loc) = window.surface_under(pos - render_loc.to_f64(), WindowSurfaceType::ALL)?;
        let target = match window.x11_surface() {
            Some(x11) => PointerFocusTarget::X11Surface(x11.clone()),
            None => PointerFocusTarget::WlSurface(surface),
        };
        Some(Under::Surface(target, (surface_loc + render_loc).to_f64()))
    }

    pub(crate) fn focus_under(&mut self, pos: Point<f64, Logical>) -> Option<(PointerFocusTarget, Point<f64, Logical>)> {
        let under = self.under(pos);
        let mut cursor_ui = false;
        let mut border_cursor = None;
        let mut tb_hover = None;
        let mut ui_hover = None;
        let result = match under {
            Under::Surface(t, l) => Some((t, l)),
            Under::Titlebar(window, local) => {
                cursor_ui = true;
                let w = self.titlebar_rect(&window).map(|r| r.size.w).unwrap_or(0);
                tb_hover = crate::ui::Ui::titlebar_button_at(w, local).map(|b| (window.id(), b as u8));
                None
            }
            Under::Resize(_, edges) => {
                cursor_ui = true;
                border_cursor = Some(edges.cursor());
                None
            }
            Under::Ui(hit) => {
                cursor_ui = true;
                ui_hover = Some(hit);
                None
            }
            Under::Nothing => {
                cursor_ui = true;
                None
            }
        };
        if self.ui.hover != ui_hover {
            self.ui.hover = ui_hover;
            self.ui.mark_dirty();
        }
        if self.ui.titlebar_hover != tb_hover {
            self.ui.titlebar_hover = tb_hover;
            self.ui.mark_dirty();
        }
        if !self.pointer.is_grabbed() {
            // A native client is allowed not to set a cursor on enter. Keep
            // shell resize hover separate so it cannot leak into that client.
            let next = cursor_ui.then_some(border_cursor.unwrap_or_default());
            if self.shell_cursor != next {
                self.shell_cursor = next;
                self.queue_redraw_all();
            }
            if result.as_ref().map(|(target, _)| target) != self.pointer.current_focus().as_ref() {
                self.cursor_status = CursorImageStatus::default_named();
                self.queue_redraw_all();
            }
        }
        result
    }

    /// Mapping, closing and resizing windows can change what is under a
    /// stationary pointer. Deliver enter/leave without waiting for mouse motion.
    pub(crate) fn refresh_pointer_focus(&mut self) {
        if self.pointer.is_grabbed() || self.screenshot_active() || self.auth.is_some() || self.greeter.is_some() {
            return;
        }
        let pointer = self.pointer.clone();
        let pos = pointer.current_location();
        let focus = self.focus_under(pos);
        // Do not manufacture motion on every event-loop iteration: clients
        // such as Steam can repaint in response even when nothing moved.
        if focus.as_ref().map(|(target, _)| target) == pointer.current_focus().as_ref() {
            return;
        }
        pointer.motion(self, focus, &MotionEvent {
            location: pos,
            serial: SERIAL_COUNTER.next_serial(),
            time: smithay::backend::input::InputTime::from_millis(self.start_time.elapsed().as_millis() as u32),
        });
        pointer.frame(self);
    }

    pub(crate) fn recover_pointer(&mut self) {
        let pointer = self.pointer.clone();
        pointer.set_location(self.clamp_to_outputs(pointer.current_location()));
        self.refresh_pointer_focus();
    }

    fn clamp_to_outputs(&self, pos: Point<f64, Logical>) -> Point<f64, Logical> {
        let geos: Vec<_> = self.outputs.iter().filter_map(|o| self.output_geometry(o)).collect();
        if geos.iter().any(|g| g.to_f64().contains(pos)) || geos.is_empty() {
            return pos;
        }
        // Clamp into the nearest output.
        geos.iter()
            .map(|g| {
                let x = pos.x.clamp(g.loc.x as f64, (g.loc.x + g.size.w) as f64 - 1.0);
                let y = pos.y.clamp(g.loc.y as f64, (g.loc.y + g.size.h) as f64 - 1.0);
                Point::from((x, y))
            })
            .min_by(|a: &Point<f64, Logical>, b| {
                let da = (a.x - pos.x).powi(2) + (a.y - pos.y).powi(2);
                let db = (b.x - pos.x).powi(2) + (b.y - pos.y).powi(2);
                da.total_cmp(&db)
            })
            .unwrap_or(pos)
    }

    /// Updates a Settings or volume slider being dragged.
    fn drag_slider(&mut self, pos: Point<f64, Logical>) -> bool {
        if self.ui.volume_drag {
            if let Some(output) = self.output_under(pos)
                && let Some(geo) = self.output_geometry(&output)
            {
                let (tx, tw, _) = self.ui.volume_track(geo);
                let v = ((pos.x - geo.loc.x as f64 - tx) / tw).clamp(0.0, 1.0) as f32;
                self.set_volume(v, false);
            }
            return true;
        }
        if self.ui.move_settings(pos) {
            self.queue_redraw_all();
            return true;
        }
        let Some(id) = self.ui.settings.as_ref().and_then(|s| s.drag) else {
            return false;
        };
        let Some(output) = self.output_under(pos) else {
            return false;
        };
        let Some(geo) = self.output_geometry(&output) else {
            return false;
        };
        let view = self.settings_view(&output);
        if let Some(v) = self.ui.settings_slider_value(geo, pos, &view, id) {
            self.set_slider(&output, id, v);
        }
        true
    }

    fn on_pointer_move<I: InputBackend>(&mut self, event: I::PointerMotionEvent) {
        let serial = SERIAL_COUNTER.next_serial();
        let pointer = self.pointer.clone();
        let mut pos = pointer.current_location();
        self.pointer_hidden_until_motion = false;

        let selection_pos = self.clamp_to_outputs(pos + event.delta());
        if self.screenshot_motion(selection_pos, event.time()) { return; }

        let under = self.focus_under(pos);
        let mut locked = false;
        let mut confine_region = None;
        let mut confined = false;
        // Constraint regions arrive in the client's own units (X11 apps are
        // scaled 2x at 200%), so compare in those.
        let mut client_scale = 1.0;
        if let Some((surface, surface_loc)) = under
            .as_ref()
            .and_then(|(t, l)| Some((t.wl_surface()?.into_owned(), *l)))
        {
            client_scale = self.client_scale_of(&surface);
            with_pointer_constraint(&surface, &pointer, |constraint| match constraint {
                Some(c) if c.is_active() => {
                    if !c.region().is_none_or(|r| r.contains((pos - surface_loc).upscale(client_scale).to_i32_round())) {
                        return;
                    }
                    match &*c {
                        PointerConstraint::Locked(_) => locked = true,
                        PointerConstraint::Confined(conf) => {
                            confined = true;
                            confine_region = conf.region().cloned();
                        }
                    }
                }
                _ => {}
            });
        }

        pointer.relative_motion(
            self,
            under.clone(),
            &RelativeMotionEvent {
                delta: event.delta(),
                delta_unaccel: event.delta_unaccel(),
                time: event.time(),
            },
        );
        if locked {
            pointer.frame(self);
            return;
        }

        let mut delta = self.clamp_to_outputs(pos + event.delta()) - pos;
        if confined
            && let (Some((_, surface_loc)), Some(region)) = (&under, &confine_region)
        {
            if !region.contains((pos + Point::from((delta.x, 0.0)) - *surface_loc).upscale(client_scale).to_i32_round()) {
                delta.x = 0.0;
            }
            if !region.contains((pos + Point::from((0.0, delta.y)) - *surface_loc).upscale(client_scale).to_i32_round()) {
                delta.y = 0.0;
            }
        }
        pos += delta;
        let new_under = self.focus_under(pos);
        if confined
            && let Some((old, _)) = &under
            && new_under.as_ref().map(|(t, _)| t) != Some(old)
        {
            pointer.frame(self);
            return;
        }
        pointer.motion(
            self,
            new_under.clone(),
            &MotionEvent {
                location: pos,
                serial,
                time: event.time(),
            },
        );
        pointer.frame(self);
        self.drag_slider(pos);
        self.maybe_activate_constraint(new_under, pos);
        self.queue_redraw_all();
    }

    fn on_pointer_move_absolute<I: InputBackend>(&mut self, event: I::PointerMotionAbsoluteEvent) {
        let Some(output) = self.outputs.first().cloned() else {
            return;
        };
        let Some(geo) = self.output_geometry(&output) else {
            return;
        };
        let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
        self.pointer_hidden_until_motion = false;
        if self.screenshot_motion(pos, event.time()) { return; }
        let serial = SERIAL_COUNTER.next_serial();
        let under = self.focus_under(pos);
        let pointer = self.pointer.clone();
        pointer.motion(
            self,
            under.clone(),
            &MotionEvent {
                location: pos,
                serial,
                time: event.time(),
            },
        );
        pointer.frame(self);
        self.drag_slider(pos);
        self.maybe_activate_constraint(under, pos);
        self.queue_redraw_all();
    }

    fn maybe_activate_constraint(&mut self, under: Option<(PointerFocusTarget, Point<f64, Logical>)>, pos: Point<f64, Logical>) {
        let Some((surface, loc)) = under.and_then(|(t, l)| Some((t.wl_surface()?.into_owned(), l))) else {
            return;
        };
        if !self.constraint_focus_allowed(&surface) { return; }
        let pointer = self.pointer.clone();
        with_pointer_constraint(&surface, &pointer, |constraint| {
            if let Some(c) = constraint
                && !c.is_active()
                && c.region().is_none_or(|r| r.contains((pos - loc).to_i32_round()))
            {
                c.activate();
            }
        });
    }

    fn on_pointer_button<I: InputBackend>(&mut self, event: I::PointerButtonEvent) {
        self.dispatch_pointer_button(event.button_code(), event.state(), event.time());
    }

    pub(crate) fn dispatch_pointer_button(&mut self, button: u32, state: ButtonState, time: smithay::backend::input::InputTime) {
        if self.screenshot_button(button, state) { return; }
        let serial = SERIAL_COUNTER.next_serial();
        let pointer = self.pointer.clone();
        let pos = pointer.current_location();
        let mods = self.keyboard.modifier_state();

        if self.auth.is_some() {
            if state == ButtonState::Pressed
                && let Some(geo) = self.output_under(pos).and_then(|o| self.output_geometry(&o))
            {
                match self.ui.auth_hit(geo, pos) {
                    Some(crate::ui::polkit::AuthHit::Confirm) => self.auth_submit(),
                    Some(crate::ui::polkit::AuthHit::Cancel) => self.auth_cancel(),
                    _ => {}
                }
            }
            self.queue_redraw_all();
            return;
        }
        if self.greeter.is_some() {
            if state == ButtonState::Pressed {
                self.greeter_click(pos);
            }
            self.queue_redraw_all();
            return;
        }

        if state == ButtonState::Released
            && let Some(s) = &mut self.ui.settings
        {
            s.moving = None;
            if s.drag.take().is_some() {
                self.config.save();
            }
        }
        if state == ButtonState::Released && self.ui.volume_drag {
            self.ui.volume_drag = false;
            if let Some((v, _)) = self.ui.volume {
                self.set_volume(v, true);
            }
        }

        if state == ButtonState::Pressed && !pointer.is_grabbed() && !self.locked {
            match self.under(pos) {
                Under::Ui(hit) => {
                    self.ui_click(hit, button);
                    // Swallow the click; send it nowhere.
                    self.queue_redraw_all();
                    return;
                }
                Under::Titlebar(window, local) => {
                    self.titlebar_click(&window, local, button, serial);
                    pointer.button(
                        self,
                        &ButtonEvent {
                            button,
                            state,
                            serial,
                            time,
                        },
                    );
                    pointer.frame(self);
                    return;
                }
                Under::Resize(window, edges) => {
                    self.focus_window(Some(&window));
                    pointer.button(
                        self,
                        &ButtonEvent {
                            button,
                            state,
                            serial,
                            time,
                        },
                    );
                    if button == BTN_LEFT {
                        let seat = self.seat.clone();
                        self.start_resize(&seat, &window, edges, Some(serial));
                    }
                    pointer.frame(self);
                    return;
                }
                Under::Surface(target, _) => {
                    let window = self.window_for_target(&target);
                    if let Some(window) = &window {
                        if mods.logo && is_managed(window) {
                            // Super+drag moves, Super+right-drag resizes.
                            self.focus_window(Some(window));
                            pointer.button(
                                self,
                                &ButtonEvent {
                                    button,
                                    state,
                                    serial,
                                    time,
                                },
                            );
                            let seat = self.seat.clone();
                            if button == BTN_LEFT {
                                self.start_move(&seat, window, Some(serial));
                            } else if button == BTN_RIGHT {
                                let mut edges = self.nearest_edges(window, pos);
                                if edges.is_empty()
                                    && let Some(frame) = self.frame_rect(window)
                                {
                                    let fx = (pos.x - frame.loc.x as f64) / frame.size.w.max(1) as f64;
                                    let fy = (pos.y - frame.loc.y as f64) / frame.size.h.max(1) as f64;
                                    edges = edges.or_corner(fx, fy);
                                }
                                self.start_resize(&seat, window, edges, Some(serial));
                            }
                            pointer.frame(self);
                            return;
                        }
                        if self.focused_window().as_ref() != Some(window) && is_managed(window) {
                            self.focus_window(Some(window));
                        }
                    } else {
                        self.focus_layer_at(&target);
                    }
                }
                Under::Nothing => {}
            }
        }
        pointer.button(
            self,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }

    fn window_for_target(&self, target: &PointerFocusTarget) -> Option<Window> {
        match target {
            PointerFocusTarget::X11Surface(x11) => self
                .space()
                .elements()
                .find(|w| w.x11_surface() == Some(x11))
                .cloned(),
            PointerFocusTarget::WlSurface(surface) => {
                let mut root = surface.clone();
                while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
                    root = parent;
                }
                if let Some((_, w)) = self.window_for_surface(&root) {
                    return Some(w);
                }
                // Popups belong to their toplevel.
                let popup = self.popups.find_popup(&root)?;
                let root = smithay::desktop::find_popup_root_surface(&popup).ok()?;
                self.window_for_surface(&root).map(|(_, w)| w)
            }
        }
    }

    fn focus_layer_at(&mut self, target: &PointerFocusTarget) {
        let PointerFocusTarget::WlSurface(surface) = target else {
            return;
        };
        for output in self.outputs.clone() {
            let map = layer_map_for_output(&output);
            if let Some(layer) = map.layer_for_surface(surface, WindowSurfaceType::ALL).cloned() {
                drop(map);
                if layer.cached_state().keyboard_interactivity != KeyboardInteractivity::None {
                    let keyboard = self.keyboard.clone();
                    keyboard.set_focus(self, Some(KeyboardFocusTarget::Layer(layer)), SERIAL_COUNTER.next_serial());
                }
                return;
            }
        }
    }

    fn nearest_edges(&self, window: &Window, pos: Point<f64, Logical>) -> ResizeEdge {
        let Some(frame) = self.frame_rect(window) else {
            return ResizeEdge {
                top: false,
                bottom: true,
                left: false,
                right: true,
            };
        };
        // CSD buttons (notably Steam dialogs at 2x) sit close to the edge.
        // A wide compositor resize strip steals their clicks from the client.
        let border = if titlebar_height(window) == 0 { 3.0 } else { 6.0 };
        let x = pos.x - frame.loc.x as f64;
        let y = pos.y - frame.loc.y as f64;
        ResizeEdge {
            left: x <= border,
            right: x >= frame.size.w as f64 - border,
            top: y <= border,
            bottom: y >= frame.size.h as f64 - border,
        }
    }

    fn titlebar_click(&mut self, window: &Window, local: Point<f64, Logical>, button: u32, serial: smithay::utils::Serial) {
        let w = self.titlebar_rect(window).map(|r| r.size.w).unwrap_or(0);
        self.focus_window(Some(window));
        match (button, crate::ui::Ui::titlebar_button_at(w, local)) {
            (BTN_LEFT, Some(TitleButton::Close)) => self.close_window(window),
            (BTN_LEFT, Some(TitleButton::Maximize)) => self.toggle_mode(window, WindowMode::Maximized),
            (BTN_LEFT, Some(TitleButton::Minimize)) => self.minimize_window(window),
            (BTN_LEFT, None) => {
                // Double click maximizes.
                let now = std::time::Instant::now();
                let double = self
                    .last_titlebar_click
                    .is_some_and(|(id, t)| id == window.id() && now.duration_since(t).as_millis() < 400);
                self.last_titlebar_click = Some((window.id(), now));
                if double {
                    self.toggle_mode(window, WindowMode::Maximized);
                } else {
                    let seat = self.seat.clone();
                    // The grab begins once the button event below is processed.
                    let window = window.clone();
                    self.loop_handle.insert_idle(move |state| {
                        state.start_move(&seat, &window, Some(serial));
                    });
                }
            }
            (BTN_MIDDLE, _) => self.minimize_window(window),
            _ => {}
        }
        self.queue_redraw_all();
    }

    fn ui_click(&mut self, hit: Hit, button: u32) {
        if button == BTN_RIGHT && self.open_context_menu(&hit) {
            return;
        }
        match hit {
            Hit::MenuItem(i) => {
                if let Some(menu) = self.ui.context_menu.take() {
                    if let Some((_, action)) = menu.items.get(i).cloned() {
                        self.menu_action(action);
                    }
                }
                self.ui.mark_dirty();
            }
            Hit::MenuBackdrop => {
                self.ui.context_menu = None;
                self.ui.mark_dirty();
            }
            Hit::Pinned(app) => {
                self.ui.close_all();
                if let Some(app) = self.ui.apps.get(app).cloned() {
                    if button == BTN_LEFT {
                        self.launch_app(&app);
                    }
                }
            }
            Hit::LauncherButton | Hit::Search => self.do_action(Action::ToggleLauncher),
            Hit::TaskView => {
                if self.ui.switcher.is_some() {
                    self.ui.switcher = None;
                } else {
                    let windows = self.window_list();
                    if !windows.is_empty() {
                        self.ui.close_all();
                        self.ui.switcher = Some(Switcher { windows, index: 0 });
                    }
                }
                self.ui.mark_dirty();
            }
            Hit::Workspace(i) => {
                self.ui.close_all();
                self.switch_workspace(i);
            }
            Hit::Task(id) => {
                self.ui.close_all();
                let Some(output) = self.output_under(self.pointer.current_location()) else { return };
                let info = self.ui_info(&output);
                let group = self
                    .ui
                    .bar_items(&info)
                    .into_iter()
                    .find(|i| i.windows.contains(&id))
                    .map(|i| i.windows)
                    .unwrap_or_else(|| vec![id]);
                let windows = self.window_list();
                let find = |wid: usize| windows.iter().find(|w| w.id() == wid).cloned();
                let focused = self.focused_window();
                let focused_in_group = focused.as_ref().is_some_and(|f| group.contains(&f.id()));
                if button == BTN_MIDDLE {
                    // Middle click opens another instance, as on Windows.
                    if let Some(app) = info.tasks.iter().find(|t| t.id == id).and_then(|t| self.ui.app_for_app_id(&t.app_id)) {
                        let app = self.ui.apps[app].clone();
                        self.launch_app(&app);
                    }
                } else if focused_in_group && group.len() > 1 {
                    // Cycle through the grouped windows.
                    let pos = group.iter().position(|w| Some(*w) == focused.as_ref().map(|f| f.id())).unwrap_or(0);
                    if let Some(w) = find(group[(pos + 1) % group.len()]) {
                        self.activate_window(&w);
                    }
                } else if focused_in_group {
                    if let Some(w) = focused {
                        self.minimize_window(&w);
                    }
                } else if let Some(w) = find(id) {
                    self.activate_window(&w);
                }
            }
            Hit::Rail(RailItem::Settings) => {
                self.ui.open_settings(crate::ui::settings::Page::Display);
            }
            Hit::Rail(RailItem::Files) => {
                self.ui.close_all();
                crate::session::spawn(&self.config.files());
            }
            Hit::Rail(RailItem::Power) | Hit::PowerButton => self.toggle_power_menu(),
            Hit::Volume => {
                let open = self.ui.volume_flyout.is_none();
                self.ui.close_all();
                if open {
                    self.refresh_volume();
                    self.ui.volume_flyout = Some((std::time::Instant::now(), None));
                }
                self.ui.mark_dirty();
            }
            Hit::VolumeMute => {
                self.toggle_mute();
            }
            Hit::VolumeSlider(v) => {
                self.ui.volume_drag = true;
                self.set_volume(v, true);
            }
            Hit::VolumeFlyout => {}
            Hit::VolumeBackdrop => {
                self.ui.volume_flyout = None;
                self.ui.mark_dirty();
            }
            Hit::PowerItem(action) => self.power_action(action),
            Hit::PowerBackdrop => {
                self.ui.power_menu = None;
                self.ui.mark_dirty();
            }
            Hit::LauncherBackdrop => {
                self.ui.launcher.close();
                self.ui.mark_dirty();
            }
            Hit::LauncherApp(i) | Hit::LauncherTile(i) => {
                if let Some(app) = self.ui.apps.get(i).cloned() {
                    self.ui.launcher.close();
                    self.launch_app(&app);
                }
            }
            Hit::Notification(id) => {
                self.ui.notifications.retain(|n| n.id != id);
                if let Some(server) = &self.notify_server {
                    server.invoked(id);
                    server.closed(id, 2);
                }
                self.ui.mark_dirty();
            }
            Hit::SwitcherItem(i) => {
                if let Some(sw) = &mut self.ui.switcher {
                    sw.index = i.min(sw.windows.len().saturating_sub(1));
                }
                self.finish_switcher();
            }
            Hit::Setting(set) => {
                if let crate::ui::settings::SetHit::Slider(id, _) = &set {
                    if let Some(s) = &mut self.ui.settings {
                        s.drag = Some(*id);
                    }
                }
                self.apply_setting(set);
            }
            Hit::Network => {
                self.ui.close_all();
                self.open_single_instance("lumen-network");
            }
            Hit::Bluetooth => {
                self.ui.close_all();
                self.open_single_instance("lumen-bluetooth");
            }
            Hit::Tray(index) => {
                self.ui.close_all();
                if let Some(item) = self.ui.tray_items.get(index).cloned() {
                    if item.is_steam() {
                        // Steam's tray entry only opens a menu, so ask Steam itself for its window.
                        self.unminimize_steam();
                        crate::session::spawn("steam steam://open/main");
                    } else if let Some(events) = self.tray_events.clone() {
                        let at = self.pointer.current_location().to_i32_round();
                        item.activate(at.x, at.y, events);
                    }
                }
            }
            Hit::Clock | Hit::Status | Hit::BarEmpty | Hit::LauncherSearch => {
                self.ui.close_all();
            }
        }
    }

    /// Opens a right-click menu for taskbar buttons and start menu apps.
    fn open_context_menu(&mut self, hit: &Hit) -> bool {
        use crate::ui::{ContextMenu, MenuAction};
        let Some(output) = self.output_under(self.pointer.current_location()) else { return false };
        let Some(geo) = self.output_geometry(&output) else { return false };
        let local = (self.pointer.current_location() - geo.loc.to_f64()).to_i32_round();
        let info = self.ui_info(&output);
        let (title, items, up, anchor) = match hit {
            Hit::Task(_) | Hit::Pinned(_) => {
                let Some(item) = self.ui.bar_items(&info).into_iter().find(|i| &i.hit == hit) else { return false };
                let mut items = Vec::new();
                let title = item
                    .app
                    .map(|a| self.ui.apps[a].name.clone())
                    .unwrap_or_else(|| item.app_id.clone());
                if let Some(app) = item.app {
                    items.push((self.ui.apps[app].name.clone(), MenuAction::Launch(app)));
                    let id = self.ui.apps[app].id.clone();
                    if self.ui.is_pinned_taskbar(&id) {
                        items.push(("Unpin from taskbar".into(), MenuAction::UnpinTaskbar(id)));
                    } else {
                        items.push(("Pin to taskbar".into(), MenuAction::PinTaskbar(id)));
                    }
                }
                if !item.windows.is_empty() {
                    let label = if item.windows.len() > 1 { "Close all windows" } else { "Close window" };
                    items.push((label.into(), MenuAction::CloseWindows(item.windows.clone())));
                }
                let bar_top = geo.size.h - crate::ui::BAR_HEIGHT;
                (title, items, true, (local.x - 24, bar_top - 4).into())
            }
            Hit::LauncherApp(app) | Hit::LauncherTile(app) => {
                let app = *app;
                let entry = self.ui.apps[app].clone();
                let mut items = vec![("Open".to_string(), MenuAction::Launch(app))];
                let start_pins = self.start_pins();
                if start_pins.contains(&entry.id) {
                    items.push(("Unpin from Start".into(), MenuAction::UnpinStart(entry.id.clone())));
                } else {
                    items.push(("Pin to Start".into(), MenuAction::PinStart(entry.id.clone())));
                }
                if self.ui.is_pinned_taskbar(&entry.id) {
                    items.push(("Unpin from taskbar".into(), MenuAction::UnpinTaskbar(entry.id.clone())));
                } else {
                    items.push(("Pin to taskbar".into(), MenuAction::PinTaskbar(entry.id.clone())));
                }
                (entry.name, items, false, local)
            }
            Hit::Tray(index) => {
                self.ui.close_all();
                if let (Some(item), Some(events)) = (self.ui.tray_items.get(*index).cloned(), self.tray_events.clone()) {
                    let bar_top = geo.size.h - crate::ui::BAR_HEIGHT;
                    item.open_menu(local.x, local.y, (local.x - 24, bar_top - 4), events);
                }
                self.queue_redraw_all();
                return true;
            }
            _ => return false,
        };
        if items.is_empty() {
            return false;
        }
        self.ui.context_menu = Some(ContextMenu {
            anchor,
            up,
            title,
            items,
            opened: std::time::Instant::now(),
        });
        self.ui.mark_dirty();
        self.queue_redraw_all();
        true
    }

    /// Start menu tiles as desktop ids (the defaults until the user pins something).
    fn start_pins(&self) -> Vec<String> {
        if self.ui.pinned.is_empty() {
            self.ui.pinned_apps().into_iter().map(|i| self.ui.apps[i].id.clone()).collect()
        } else {
            self.ui.pinned.clone()
        }
    }

    fn menu_action(&mut self, action: crate::ui::MenuAction) {
        use crate::ui::MenuAction;
        match action {
            MenuAction::Launch(app) => {
                self.ui.close_all();
                if let Some(app) = self.ui.apps.get(app).cloned() {
                    self.launch_app(&app);
                }
            }
            MenuAction::PinTaskbar(id) => {
                if !self.ui.is_pinned_taskbar(&id) {
                    self.ui.taskbar_pins.push(id);
                }
                self.config.taskbar = Some(self.ui.taskbar_pins.clone());
                self.config.save();
            }
            MenuAction::UnpinTaskbar(id) => {
                self.ui.taskbar_pins.retain(|p| *p != id);
                self.config.taskbar = Some(self.ui.taskbar_pins.clone());
                self.config.save();
            }
            MenuAction::PinStart(id) => {
                let mut pins = self.start_pins();
                if !pins.contains(&id) {
                    pins.push(id);
                }
                self.ui.pinned = pins.clone();
                self.config.pinned = pins;
                self.config.save();
            }
            MenuAction::UnpinStart(id) => {
                let mut pins = self.start_pins();
                pins.retain(|p| *p != id);
                self.ui.pinned = pins.clone();
                self.config.pinned = pins;
                self.config.save();
            }
            MenuAction::CloseWindows(ids) => {
                for w in self.window_list().into_iter().filter(|w| ids.contains(&w.id())) {
                    self.close_window(&w);
                }
            }
            MenuAction::Tray { bus, path, id, enabled, shows_window } => {
                // Steam navigates its window but won't bring it back from minimized.
                if enabled && shows_window && self.ui.tray_items.iter().any(|item| item.is_steam() && item.owns_bus(&bus)) {
                    self.unminimize_steam();
                }
                if enabled {
                    crate::tray::click_menu_item(bus, path, id);
                }
            }
        }
        self.ui.mark_dirty();
        self.queue_redraw_all();
    }

    fn on_pointer_axis<I: InputBackend>(&mut self, event: I::PointerAxisEvent) {
        if self.screenshot_active() { return; }
        let source = event.source();
        let h = event
            .amount(Axis::Horizontal)
            .unwrap_or_else(|| event.amount_v120(Axis::Horizontal).unwrap_or(0.0) * 15.0 / 120.0);
        let mut v = event
            .amount(Axis::Vertical)
            .unwrap_or_else(|| event.amount_v120(Axis::Vertical).unwrap_or(0.0) * 15.0 / 120.0);
        if self.config.input.natural_scroll && source == AxisSource::Finger {
            v = -v;
        }
        let speed = scroll_speed(self.config.input.scroll_speed);

        let pos = self.pointer.current_location();
        if let Under::Ui(hit) = self.under(pos) {
            self.scroll_accum += v;
            let steps = (self.scroll_accum / 15.0).trunc() as i32;
            if steps != 0 {
                self.scroll_accum -= steps as f64 * 15.0;
                match hit {
                    Hit::LauncherApp(_) | Hit::LauncherSearch | Hit::LauncherBackdrop => {
                        self.ui.launcher.scroll(steps, 600.0);
                        // Scrolling changes the row under a stationary mouse.
                        self.ui.hover = match self.under(pos) { Under::Ui(hit) => Some(hit), _ => None };
                        self.ui.mark_dirty();
                    }
                    Hit::Volume | Hit::VolumeFlyout | Hit::VolumeSlider(_) | Hit::VolumeMute => {
                        let cur = self.ui.volume.map(|(v, _)| v).unwrap_or(0.5);
                        self.set_volume((cur - steps.signum() as f32 * 0.02).clamp(0.0, 1.0), true);
                    }
                    Hit::Workspace(_) | Hit::TaskView => {
                        self.do_action(Action::WorkspaceRelative(steps.signum()));
                    }
                    _ => {}
                }
            }
            self.queue_redraw_all();
            return;
        }

        let mut frame = AxisFrame::new(event.time()).source(source);
        // Scroll speed scales apps' scrolling, not the shell's own step-wise UI above.
        if h != 0.0 {
            frame = frame.value(Axis::Horizontal, h * speed);
            if let Some(d) = event.amount_v120(Axis::Horizontal) {
                frame = frame.v120(Axis::Horizontal, (d * speed).round() as i32);
            }
        }
        if v != 0.0 {
            frame = frame.value(Axis::Vertical, v * speed);
            if let Some(d) = event.amount_v120(Axis::Vertical) {
                let d = if self.config.input.natural_scroll && source == AxisSource::Finger { -d } else { d };
                frame = frame.v120(Axis::Vertical, (d * speed).round() as i32);
            }
        }
        if source == AxisSource::Finger {
            if event.amount(Axis::Horizontal) == Some(0.0) {
                frame = frame.stop(Axis::Horizontal);
            }
            if event.amount(Axis::Vertical) == Some(0.0) {
                frame = frame.stop(Axis::Vertical);
            }
        }
        let pointer = self.pointer.clone();
        pointer.axis(self, frame);
        pointer.frame(self);
    }
}

/// The configured scroll multiplier, kept to a sane range.
pub fn scroll_speed(configured: f64) -> f64 {
    if configured.is_finite() { configured.clamp(SCROLL_SPEED.0, SCROLL_SPEED.1) } else { 1.0 }
}

/// Slowest and fastest scroll speed the Mouse settings offer.
pub const SCROLL_SPEED: (f64, f64) = (0.5, 4.0);

impl ResizeEdge {
    /// Super+right-drag near the centre picks the closest corner.
    fn or_corner(self, fx: f64, fy: f64) -> Self {
        if !self.is_empty() {
            return self;
        }
        ResizeEdge {
            left: fx < 0.5,
            right: fx >= 0.5,
            top: fy < 0.5,
            bottom: fy >= 0.5,
        }
    }
}

fn is_super(sym: Keysym) -> bool {
    sym == Keysym::Super_L || sym == Keysym::Super_R
}

fn vt_for(sym: Keysym) -> Option<i32> {
    let raw = sym.raw();
    let first = Keysym::XF86_Switch_VT_1.raw();
    let last = Keysym::XF86_Switch_VT_12.raw();
    (first..=last).contains(&raw).then(|| (raw - first + 1) as i32)
}

// Alt+Tab is the reserved escape from an inhibited game/VM. Other inhibited
// bindings (including the nested Shift+Tab convenience) still belong to clients.
fn allowed_binding(mods: &ModifiersState, raw: Keysym, config: &crate::config::Config, inhibited: bool) -> Option<Action> {
    if inhibited && !(mods.alt && !mods.ctrl && !mods.logo && raw == Keysym::Tab) {
        return None;
    }
    binding(mods, raw, config)
}

fn binding(mods: &ModifiersState, raw: Keysym, config: &crate::config::Config) -> Option<Action> {
    use Keysym as K;
    let digit = |k: Keysym| -> Option<usize> {
        let r = k.raw();
        (K::_1.raw()..=K::_9.raw())
            .contains(&r)
            .then(|| (r - K::_1.raw()) as usize)
    };
    match raw {
        K::XF86_AudioRaiseVolume => return Some(Action::Volume(5)),
        K::XF86_AudioLowerVolume => return Some(Action::Volume(-5)),
        K::XF86_AudioMute => return Some(Action::Mute),
        K::XF86_MonBrightnessUp => return Some(Action::Brightness(5)),
        K::XF86_MonBrightnessDown => return Some(Action::Brightness(-5)),
        // Most layouts turn Alt+Print into Sys_Req.
        K::Print | K::Sys_Req if mods.alt && mods.shift => return Some(Action::ScreenshotWindow),
        K::Print if mods.shift => return Some(Action::ScreenshotArea),
        K::Print => return Some(Action::Screenshot),
        _ => {}
    }
    if mods.ctrl && mods.shift && !mods.alt && !mods.logo && matches!(raw, K::r | K::R) {
        return Some(Action::StopRecording);
    }
    if mods.ctrl && mods.shift && !mods.alt && !mods.logo && raw == K::Escape {
        return Some(Action::Spawn("lumen-monitor".into()));
    }
    if mods.alt && !mods.logo && raw == K::Tab {
        return Some(if mods.shift { Action::SwitcherPrev } else { Action::SwitcherNext });
    }
    // Nested inside another desktop, that desktop eats Alt+Tab; use Shift+Tab instead.
    if !crate::session::is_session() && mods.shift && !mods.alt && !mods.ctrl && !mods.logo && raw == K::Tab {
        return Some(Action::SwitcherNext);
    }
    if mods.alt && raw == K::F4 {
        return Some(Action::Close);
    }
    if !mods.logo {
        return None;
    }
    if let Some(i) = digit(raw) {
        return Some(if mods.shift { Action::MoveToWorkspace(i) } else { Action::Workspace(i) });
    }
    Some(match (raw, mods.shift) {
        (K::Return, false) | (K::t, false) => Action::Spawn(config.terminal()),
        (K::e, false) => Action::Spawn(config.files()),
        (K::b, false) => Action::Spawn(config.browser()),
        (K::space, false) | (K::a, false) => Action::ToggleLauncher,
        (K::q, false) | (K::w, false) => Action::Close,
        (K::f, false) => Action::ToggleFullscreen,
        (K::Up, false) => Action::ToggleMaximize,
        (K::Down, false) => Action::Minimize,
        (K::Left, false) => Action::TileLeft,
        (K::Right, false) => Action::TileRight,
        (K::Page_Up, false) | (K::Left, true) => Action::WorkspaceRelative(-1),
        (K::Page_Down, false) | (K::Right, true) => Action::WorkspaceRelative(1),
        (K::Tab, false) => Action::SwitcherNext,
        (K::i, false) => Action::Settings,
        (K::H, true) | (K::h, true) => Action::ToggleHdr,
        (K::V, true) | (K::v, true) => Action::CycleVrr,
        (K::E, true) | (K::e, true) | (K::Escape, false) => Action::PowerMenu,
        (K::S, true) | (K::s, true) => Action::Screenshot,
        _ => return None,
    })
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;

    #[test]
    fn shift_print_captures_an_area() {
        let config = crate::config::Config::default();
        let mut mods = ModifiersState::default();
        assert!(matches!(binding(&mods, Keysym::Print, &config), Some(Action::Screenshot)));
        mods.shift = true;
        assert!(matches!(binding(&mods, Keysym::Print, &config), Some(Action::ScreenshotArea)));
    }

    #[test]
    fn alt_shift_print_captures_the_active_window() {
        let config = crate::config::Config::default();
        let mods = ModifiersState { alt: true, shift: true, ..Default::default() };
        assert!(matches!(binding(&mods, Keysym::Print, &config), Some(Action::ScreenshotWindow)));
        assert!(matches!(binding(&mods, Keysym::Sys_Req, &config), Some(Action::ScreenshotWindow)));
    }

    #[test]
    fn inhibition_reserves_only_alt_tab() {
        let config = crate::config::Config::default();
        let mut mods = ModifiersState { alt: true, ..Default::default() };
        assert!(matches!(allowed_binding(&mods, Keysym::Tab, &config, true), Some(Action::SwitcherNext)));
        mods.shift = true;
        assert!(matches!(allowed_binding(&mods, Keysym::Tab, &config, true), Some(Action::SwitcherPrev)));
        mods.ctrl = true;
        assert!(allowed_binding(&mods, Keysym::Tab, &config, true).is_none());
        mods = ModifiersState { logo: true, ..Default::default() };
        assert!(allowed_binding(&mods, Keysym::Tab, &config, true).is_none());
        for sym in [Keysym::q, Keysym::Return, Keysym::Print, Keysym::XF86_AudioRaiseVolume] {
            assert!(allowed_binding(&mods, sym, &config, true).is_none());
        }
        mods = ModifiersState { alt: true, ..Default::default() };
        assert!(allowed_binding(&mods, Keysym::F4, &config, true).is_none());
        assert!(matches!(allowed_binding(&mods, Keysym::F4, &config, false), Some(Action::Close)));
        assert!(allowed_binding(&mods, Keysym::a, &config, false).is_none());
    }
}
