//! Settings' look: always the keyboard-and-mouse look (the owner, Dec 5, 2026: "remove the controller look from all
//! the apps they just suck"). A controller still moves around it (red flag 21). The old choice in
//! ~/.config/nimbus/settings-app.json ("controllerLook") is left as it is and no longer read.

use std::sync::atomic::{AtomicU8, Ordering};

/// 2: never the controller look.
static PREF: AtomicU8 = AtomicU8::new(2);

/// The look never follows what you use any more.
pub fn auto() -> bool {
    PREF.load(Ordering::Relaxed) == 0
}
pub fn set_current(_v: &str) {
    PREF.store(2, Ordering::Relaxed);
}

/// Always "never".
pub fn read() -> &'static str {
    "never"
}

/// Some(false): never the controller look.
pub fn fixed(_v: &str) -> Option<bool> {
    Some(false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_controller_look_is_gone() {
        super::set_current("always");
        assert!(!super::auto());
        assert_eq!(super::fixed(super::read()), Some(false));
    }
}
