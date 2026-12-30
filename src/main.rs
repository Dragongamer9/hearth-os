//! Lumen: a minimal Wayland desktop with Material You theming, VRR and HDR.

mod anim;
mod backlight;
mod audio;
mod backend;
mod color;
mod color_protocol;
mod config;
mod cursor;
mod cursor_test;
mod wallpaper_test;
mod anim_test;
mod x11_window_test;
mod edid;
mod focus;
mod handlers;
mod hdr;
mod input;
mod keyboard_test;
mod layout_test;
mod polkit_agent;
mod render;
mod screenshot;
mod recording;
mod resize_test;
mod snap_test;
mod session;
mod settings_apply;
mod shell;
mod state;
mod theme;
mod tray;
mod ui;

use std::time::Duration;

use smithay::reexports::calloop::{
    channel,
    timer::{TimeoutAction, Timer},
};
use tracing::{error, info};

use crate::{
    state::Lumen,
    ui::notify::{NotifyEvent, NotifyServer},
};

fn init_logging(to_file: bool) {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("LUMEN_LOG")
        .or_else(|_| EnvFilter::try_from_default_env())
        .unwrap_or_else(|_| EnvFilter::new("info,smithay=warn"));
    if to_file {
        let dir = config::state_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("lumen.log");
        // Keep the previous session's log for debugging crashes.
        let _ = std::fs::rename(&path, dir.join("lumen.log.old"));
        if let Ok(file) = std::fs::File::create(&path) {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_ansi(false)
                .with_writer(std::sync::Mutex::new(file))
                .init();
            return;
        }
    }
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

fn usage() {
    println!(
        "lumen {}\n\n\
         Usage: lumen [--nested | --tty] [--greeter]\n\n\
         \x20 --nested   run in a window inside another desktop (default when one is running)\n\
         \x20 --tty      run as the desktop session on a VT (default from a text console)\n\
         \x20 --greeter  run the login screen (as greetd's greeter)\n\n\
         Config: {}",
        env!("CARGO_PKG_VERSION"),
        config::Config::path().display()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        usage();
        return;
    }
    if args.iter().any(|a| a == "--share-theme") {
        // Used by tools/install-greeter.sh: hand the current look to the login screen.
        config::Config::load().share_with_greeter();
        return;
    }
    let greeter = args.iter().any(|a| a == "--greeter");
    session::set_greeter(greeter);
    let nested = if args.iter().any(|a| a == "--tty") {
        false
    } else if args.iter().any(|a| a == "--nested") {
        true
    } else {
        std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()
    };
    session::set_session(!nested && !greeter);
    // The greeter logs to greetd's journal.
    init_logging(!nested && !greeter);
    info!(version = env!("CARGO_PKG_VERSION"), nested, "starting Lumen");

    let config = config::Config::load();
    ui::set_animations(config.appearance.animations);
    let result = if nested {
        backend::winit::run(config)
    } else {
        backend::udev::run(config)
    };
    if let Err(err) = result {
        error!("fatal: {err}");
        eprintln!("lumen: {err}");
        std::process::exit(1);
    }
    info!("Lumen exited");
}

/// Common startup once the backend has created the first outputs.
pub fn startup(state: &mut Lumen) {
    session::setup_environment(&state.socket_name);
    resize_test::install(state);
    snap_test::install(state);
    layout_test::install(state);
    cursor_test::install(state);
    wallpaper_test::install(state);
    keyboard_test::install(state);
    anim_test::install(state);
    x11_window_test::install(state);
    if session::is_greeter() {
        state.greeter = Some(ui::greeter::Greeter::new());
        // Signing-in results arrive on a worker thread; check a few times a second.
        let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_millis(50)), |_, _, state| {
            let quit = state.greeter.as_mut().is_some_and(|g| g.poll());
            if quit {
                info!("signed in; handing over to the session");
                state.loop_signal.stop();
                return TimeoutAction::Drop;
            }
            if state.greeter.as_ref().is_some_and(|g| g.animating()) {
                state.queue_redraw_all();
            }
            TimeoutAction::ToDuration(Duration::from_millis(50))
        });
        watch_screenshot_requests(state);
        return;
    }
    if session::is_session() {
        state.config.share_with_greeter();
    }
    state.audio = Some(audio::Audio::start(&state.loop_handle));
    if let Some(audio) = state.audio.as_mut() {
        audio.send(audio::AudioCmd::Refresh);
    }
    state.start_xwayland();

    // Nested runs can borrow the agent for testing: LUMEN_POLKIT_TEST=1.
    if session::is_session() || std::env::var_os("LUMEN_POLKIT_TEST").is_some() {
        state.start_polkit_agent();
    }

    if session::is_session() {
        let (tx, rx) = channel::channel::<tray::TrayEvent>();
        state.tray_events = Some(tx.clone());
        state.tray = Some(tray::start(tx));
        let _ = state.loop_handle.insert_source(rx, |event, _, state| {
            if let channel::Event::Msg(event) = event {
                match event {
                    tray::TrayEvent::Items(items) => {
                        state.ui.tray_items = items;
                        state.ui.tray_generation += 1;
                    }
                    tray::TrayEvent::Network(link) => state.ui.network = link,
                    tray::TrayEvent::Launch(app) => {
                        if state.ui.apps.iter().any(|known| known.id == app) {
                            session::spawn(&app);
                        }
                    }
                    tray::TrayEvent::Menu(menu) => state.ui.open_tray_menu(menu),
                }
                state.ui.mark_dirty();
                state.queue_redraw_all();
            }
        });
    }

    if session::is_session() {
        let (tx, rx) = channel::channel::<NotifyEvent>();
        state.notify_server = NotifyServer::start(tx);
        let _ = state.loop_handle.insert_source(rx, |event, _, state| {
            if let channel::Event::Msg(event) = event {
                match event {
                    NotifyEvent::Show(n) => {
                        state.ui.notifications.retain(|x| x.id != n.id);
                        state.ui.notifications.insert(0, n);
                    }
                    NotifyEvent::Close(id) => {
                        state.ui.notifications.retain(|x| x.id != id);
                        if let Some(server) = &state.notify_server {
                            server.closed(id, 3);
                        }
                    }
                }
                state.ui.mark_dirty();
                state.queue_redraw_all();
            }
        });
    }

    // Clock, timeouts and animations.
    let _ = state
        .loop_handle
        .insert_source(Timer::from_duration(Duration::from_millis(500)), |_, _, state| {
            if state.ui.tick() {
                state.queue_redraw_all();
            }
            TimeoutAction::ToDuration(Duration::from_millis(500))
        });

    // Self-test hook: LUMEN_TEST_SCREENSHOT=path [LUMEN_TEST_DELAY=secs] [LUMEN_TEST_EXIT=1].
    if let Ok(path) = std::env::var("LUMEN_TEST_SCREENSHOT") {
        let delay = std::env::var("LUMEN_TEST_DELAY")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3.0);
        let exit = std::env::var_os("LUMEN_TEST_EXIT").is_some();
        if std::env::var("LUMEN_TEST_OPEN").as_deref() == Ok("launcher") {
            state.ui.open_launcher();
        }
        let _ = state.loop_handle.insert_source(
            Timer::from_duration(Duration::from_secs_f64(delay)),
            move |_, _, state| {
                if let Some(output) = state.outputs.first().cloned() {
                    match backend::screenshot_to(state, &output, std::path::Path::new(&path)) {
                        Ok(()) => info!(path, "test screenshot written"),
                        Err(err) => error!("test screenshot failed: {err}"),
                    }
                }
                if exit {
                    state.loop_signal.stop();
                }
                TimeoutAction::Drop
            },
        );
    }

    session::run_autostart(&state.config.autostart.clone());

    // Development helpers for the nested window.
    if let Ok(cmd) = std::env::var("LUMEN_DEV_SPAWN")
        && !cmd.is_empty()
    {
        let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_millis(800)), move |_, _, _| {
            session::spawn(&cmd);
            TimeoutAction::Drop
        });
    }
    // Nested development only: `echo launcher > ~/.local/state/lumen/dev-command`.
    if !session::is_session() {
        let cmd_file = config::state_dir().join("dev-command");
        let _ = state
            .loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(300)), move |_, _, state| {
                if let Ok(cmd) = std::fs::read_to_string(&cmd_file) {
                    let _ = std::fs::remove_file(&cmd_file);
                    match cmd.trim() {
                        "launcher" => state.ui.open_launcher(),
                        "volume" => {
                            state.ui.close_all();
                            if let Some(audio) = state.audio.as_mut() {
                                audio.send(audio::AudioCmd::Refresh);
                            }
                            state.ui.volume_flyout = Some((std::time::Instant::now(), None));
                        }
                        "settings" => state.ui.open_settings(ui::settings::Page::Display),
                        "audio" => state.ui.open_settings(ui::settings::Page::Audio),
                        "close" => state.ui.close_all(),
                        // Development: a slow ghost of the focused window, to inspect snapshots.
                        "ghost" => {
                            if let Some(w) = state.focused_window() {
                                state.push_ghost(&w, crate::anim::GhostKind::Minimize, std::time::Duration::from_secs(5));
                            }
                        }
                        "float" => {
                            if let Some(w) = state.focused_window() {
                                state.set_window_mode(&w, crate::state::WindowMode::Floating);
                            }
                        }
                        "bench" => {
                            if let Some(o) = state.outputs.first().cloned()
                                && let Some(geo) = state.output_geometry(&o)
                            {
                                let scale = o.current_scale().fractional_scale();
                                state.ui.bench(geo, scale);
                            }
                        }
                        _ => {}
                    }
                    state.ui.mark_dirty();
                    state.queue_redraw_all();
                }
                TimeoutAction::ToDuration(Duration::from_millis(300))
            });
    }
    watch_screenshot_requests(state);
}

fn watch_screenshot_requests(state: &mut Lumen) {
    screenshot::install_test(state);
    recording::install(state);
    // Native clients address the Wayland socket they actually connected to.
    // Keep the old developer hook, but never let a nested compositor consume
    // the real session's requests (or vice versa).
    let requests = [
        screenshot::request_path(&state.socket_name),
        config::state_dir().join(match state.backend {
            backend::Backend::Winit(_) => "screenshot-request-nested",
            backend::Backend::Udev(_) => "screenshot-request",
        }),
    ];
    let _ = state
        .loop_handle
        .insert_source(Timer::from_duration(Duration::from_millis(50)), move |_, _, state| {
            if state.locked || state.greeter.is_some() || state.auth.is_some() {
                state.cancel_screenshot();
            }
            let request = requests.iter().find(|path| path.is_file());
            if let Some(request) = request
                && let Ok(request_text) = std::fs::read_to_string(request)
            {
                let _ = std::fs::remove_file(request);
                let mut lines = request_text.lines();
                let path = std::path::Path::new(lines.next().unwrap_or(""));
                let mode = lines.next().unwrap_or("full").trim();
                if let Err(err) = state.start_screenshot(path, mode) {
                    screenshot::report(path, &format!("error\n{err}"));
                    error!(?path, mode, "screenshot failed: {err}");
                }
            }
            TimeoutAction::ToDuration(Duration::from_millis(50))
        });
}

impl Lumen {
    /// Per-iteration housekeeping.
    pub fn refresh(&mut self) {
        for space in &mut self.workspaces {
            space.refresh();
        }
        // Advance transition clocks even when a host compositor throttles a
        // nested window or a frame has no damage. Visibility must not decide
        // whether a bounded client wait ever finishes.
        let animated: Vec<_> = self.workspaces.iter().flat_map(|s| s.elements())
            .filter(|window| crate::state::wstate(window).anim.get().is_some()).cloned().collect();
        for window in animated {
            if let (Some(mut animation), Some(frame)) = (crate::state::wstate(&window).anim.get(), self.frame_rect(&window)) {
                let active = animation.advance(frame.to_f64(), window.geometry().size).is_some();
                crate::state::wstate(&window).anim.set(active.then_some(animation));
                self.queue_redraw_all();
            }
        }
        let windows: Vec<_> = self.workspaces.iter().flat_map(|s| s.elements().cloned()).collect();
        for window in windows {
            let st = crate::state::wstate(&window);
            if let Some((size, requested)) = st.resize_requested.get()
                && (size == window.geometry().size || requested.elapsed() > Duration::from_secs(2)) {
                st.resize_requested.set(None);
            }
            if (st.anim.get().is_some() || st.resize_requested.get().is_some())
                && let Some(output) = self.output_for_window(&window) {
                // Drawing a replacement must not depend on presenting the old
                // buffer first. In particular the host can throttle a nested
                // window, and a ghost can cover the live surface completely.
                window.with_surfaces(|_, data| {
                    smithay::wayland::fractional_scale::with_fractional_scale(data,
                        |fs| fs.set_preferred_scale(output.current_scale().fractional_scale()));
                });
                let time: Duration = self.clock.now().into();
                window.send_frame(&output, time, None, |_, _| Some(output.clone()));
            }
        }
        self.popups.cleanup();
        for output in &self.outputs {
            smithay::desktop::layer_map_for_output(output).cleanup();
        }
        let alive: Vec<usize> = self
            .workspaces
            .iter()
            .flat_map(|s| s.elements().map(|w| w.id()))
            .collect();
        self.ui.retain_titlebars(&alive);
        self.refresh_pointer_focus();
        let _ = self.display_handle.flush_clients();
    }
}
