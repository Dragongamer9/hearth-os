//! firebox-rs: Firebox in Rust, Hearth's window manager remade (docs/FIREBOX-RUST.md). Being built: nothing starts it.
//!
//!   firebox-rs [-C FOLDER] ...      as today's Firebox and labwc take them (options.rs has them all)
//!   firebox-rs ctl COMMAND          one command to the running one's window IPC (ipc.rs), its answer printed
//!
//! --winit runs it in a window (nested, for tests and development), --tty-udev on the screens and input devices
//! themselves (DRM/KMS + libinput through libseat), --headless with no screen at all (drawn into memory, for CI),
//! --auto picks winit when it's started inside another desktop
//! (WAYLAND_DISPLAY or DISPLAY set) and the screens otherwise. COMMAND is started once the compositor is up (with
//! WAYLAND_DISPLAY, and DISPLAY once XWayland is ready): Desktop Mode's autostart, as KWin and labwc are given theirs.
//! It reads Hearth's settings and never writes them; it ends cleanly on SIGTERM, SIGINT or SIGHUP.

use firebox_rs::options::{Backend, Instead, Options};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("ctl") {
        std::process::exit(firebox_rs::ipc::ctl(&args[1..]));
    }
    let opts = match Options::parse(args.into_iter()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("firebox-rs: {e}\n{}", firebox_rs::options::USAGE);
            std::process::exit(2);
        }
    };
    match opts.instead {
        Some(Instead::Help) => return println!("{}", firebox_rs::options::USAGE),
        Some(Instead::Version) => return println!("Firebox in Rust (being built), on Smithay"),
        Some(Instead::Exit) => std::process::exit(firebox_rs::session::signal_running(signal_hook::consts::SIGTERM)),
        Some(Instead::Reconfigure) => std::process::exit(firebox_rs::session::signal_running(signal_hook::consts::SIGHUP)),
        #[cfg(feature = "headless")]
        Some(Instead::CheckGpu) => std::process::exit(firebox_rs::headless::check_gpu()),
        #[cfg(not(feature = "headless"))]
        Some(Instead::CheckGpu) => std::process::exit(1),
        None => {}
    }
    let filter = std::env::var("FIREBOX_RS_LOG")
        .ok()
        .or_else(|| std::env::var("RUST_LOG").ok())
        .unwrap_or_else(|| opts.log.unwrap_or("info").into());
    tracing_subscriber::fmt()
        .compact()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .init();
    let backend = opts.backend();
    firebox_rs::options::set(opts);
    firebox_rs::session::set_environment();
    match backend {
        #[cfg(feature = "winit")]
        Backend::Winit => {
            tracing::info!("Firebox: nested (winit)");
            firebox_rs::winit::run_winit();
        }
        #[cfg(feature = "udev")]
        Backend::Udev => {
            tracing::info!("Firebox: on the screens (DRM/KMS, libinput)");
            firebox_rs::udev::run_udev();
        }
        #[cfg(feature = "headless")]
        Backend::Headless => {
            tracing::info!("Firebox: headless (drawn into memory)");
            firebox_rs::headless::run_headless();
        }
        #[allow(unreachable_patterns)]
        other => {
            tracing::error!("This build has no {:?} backend", other);
            std::process::exit(2);
        }
    }
    firebox_rs::session::shutdown();
    tracing::info!("Firebox ended");
}
