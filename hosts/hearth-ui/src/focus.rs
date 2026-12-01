//! Whether this app's window is the one in front (the owner, Dec 1, 2026: "every app that has a controller mode can't
//! be moving or controlling a background controller app, only needs to control the app it's on").
//!
//! Hearth's apps read the controller themselves (each app's pad.rs), so without this every open one reacted to every
//! press. An app adds `watch()` to its subscriptions; its controller reader passes a press on only while `in_front()`.
//! It starts as in front (a window that never hears about focus, as in some full-screen sessions, still works).

use std::sync::atomic::{AtomicBool, Ordering};

static IN_FRONT: AtomicBool = AtomicBool::new(true);

/// This app's window is the one in front.
pub fn in_front() -> bool {
    IN_FRONT.load(Ordering::Relaxed)
}

/// Keeps `in_front()` up to date from the window's own focus events; sends no messages.
pub fn watch<M: Send + 'static>() -> iced::Subscription<M> {
    iced::event::listen_with(|e, _, _| {
        match e {
            iced::Event::Window(iced::window::Event::Focused) => IN_FRONT.store(true, Ordering::Relaxed),
            iced::Event::Window(iced::window::Event::Unfocused) => IN_FRONT.store(false, Ordering::Relaxed),
            _ => {}
        }
        None
    })
}
