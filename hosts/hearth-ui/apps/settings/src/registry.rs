//! Every Settings page (pages_list.rs, written from Mantel's settings-pages.js) and the 13 categories. A page is
//! built when one of the category modules (cats/*.rs, and quick.rs for the Quick tab) lists it in its PAGES: every
//! page is now (the test every_page_of_mantels_settings_is_built); one added to settings-pages.js later would show on
//! its category as "Coming next" and open nothing until it's built. The controller look (layout B) groups the
//! categories in 8 tabs (TABS, as settings-pages.js), each listing its pages on the left.

pub use crate::pages_list::{ALIASES, CATEGORIES, HEARTH_CATS, OWN_APPS, PAGES};

#[derive(Debug)]
pub struct Page {
    pub id: &'static str,
    pub cat: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub words: &'static str,
    pub parent: &'static str,
    pub hidden: bool,
    pub landing: bool,
    pub live: bool,
    /// Several pages in one: what the page is called (its parts name it as their parent).
    pub together: &'static str,
    /// It opens in a window of its own (Home server's pages, an app's settings).
    pub window: bool,
}

pub fn page(id: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.id == id)
}

pub fn cat_index(cat: &str) -> usize {
    CATEGORIES.iter().position(|c| c.0 == cat).unwrap_or(0)
}

pub fn cat_of(id: &str) -> usize {
    // A section's front page (cats/sections.rs: "sec-system") is in its section.
    if let Some(cat) = id.strip_prefix("sec-") {
        return cat_index(cat);
    }
    cat_index(page(id).map(|p| p.cat).unwrap_or("home"))
}

pub fn built(id: &str) -> bool {
    crate::cats::built(id) || crate::quick::PAGES.contains(&id)
}

/// The controller look's tabs (settings-B1/B2: Quick, System, Network, Devices, Gaming, Look, Accounts, Server) and the
/// categories in each (settings-pages.js TABS).
pub const TABS: &[(&str, &str, &[&str])] = &[
    ("quick", "Quick", &[]),
    ("system", "System", &["system", "home", "apps", "time", "updates", "a11y"]),
    ("network", "Network", &["net"]),
    ("devices", "Devices", &["bt"]),
    ("gaming", "Gaming", &["gaming"]),
    ("look", "Look", &["pers"]),
    ("accounts", "Accounts", &["accounts", "privacy"]),
    ("hearth", "Hearth", &["link", "remote", "ai", "rooms", "routines", "help"]),
    ("server", "Server", &["hs"]),
];

// ---- pages that are one page now (docs/mockups/settings-rework, Dec 22, 2026)

/// The page several pages were put together in: `id`'s own, or the one it's in. None: a page by itself.
pub fn together(id: &str) -> Option<&'static Page> {
    let id = match id {
        "sec-ai" => "ai",
        "sec-remote" => "remote-play-desktop",
        "sec-link" => "link",
        x => x,
    };
    let p = page(id)?;
    if p.hidden || p.window {
        return None;
    }
    let head = if p.parent.is_empty() { p } else { page(p.parent)? };
    (!head.together.is_empty()).then_some(head)
}

/// Its parts, in order: (the page, its name, its line). A part this PC can't use isn't there.
pub fn parts_of(head: &'static Page) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut v: Vec<(&'static str, &'static str, &'static str)> = match head.id {
        "ai" => vec![("sec-ai", "AI on this PC", "What's running, and which AI Hearth uses")],
        "remote-play-desktop" => vec![("sec-remote", "At a glance", "On or off, and who can connect")],
        "link" => vec![("sec-link", "Paired devices", "Every device you've paired, and what it shares"), ("link", "Hearth Link", "Pair, send files, share the clipboard and your games")],
        "game-mode" => vec![("game-mode", "Game Mode", "Which one, what this PC starts in, Steam and Decky")],
        _ => vec![(head.id, head.label, head.desc)],
    };
    v.extend(PAGES.iter().filter(|p| p.parent == head.id && !p.hidden && !p.window && here(p.id)).map(|p| (p.id, p.label.trim_start_matches("Info Center · "), p.desc)));
    v
}

/// The name on the page's own row and title: what it was put together as, else its own.
pub fn name(p: &'static Page) -> &'static str {
    if p.together.is_empty() { p.label } else { p.together }
}

/// Which window a page is in when it isn't Settings' own: Home server's, or an app's settings.
pub fn window_of(id: &str) -> Option<&'static str> {
    let p = page(id)?;
    p.window.then_some(if p.cat == "hs" { "hs" } else { p.id })
}

/// A part of the PC that only some have: listed only on one that has it (looked for once, only reading /sys).
pub fn here(id: &str) -> bool {
    use std::sync::OnceLock;
    fn any(dir: &str, f: impl Fn(&std::path::Path) -> bool) -> bool {
        std::fs::read_dir(dir).map(|r| r.flatten().any(|e| f(&e.path()))).unwrap_or(false)
    }
    static HAND: OnceLock<bool> = OnceLock::new();
    static TB: OnceLock<bool> = OnceLock::new();
    static PEN: OnceLock<bool> = OnceLock::new();
    if std::env::var("HEARTH_SETTINGS_ALL").is_ok_and(|v| v == "1") {
        return true; // the pictures and tests: every page
    }
    match id {
        "handheld" => *HAND.get_or_init(crate::data::is_handheld),
        "thunderbolt" => *TB.get_or_init(|| any("/sys/bus/thunderbolt/devices", |_| true)),
        "tablet" => *PEN.get_or_init(|| std::fs::read_to_string("/proc/bus/input/devices").map(|t| crate::data::has_pen(&t)).unwrap_or(false)),
        _ => true,
    }
}

/// The tab a page is in (settings-pages.js tabOf).
pub fn tab_of(id: &str) -> usize {
    if id == "quick" {
        return 0;
    }
    let cat = page(id).map(|p| p.cat).unwrap_or("");
    TABS.iter().position(|t| t.2.contains(&cat)).unwrap_or(0)
}

/// A tab's pages, for its list on the left (settings-pages.js tabPages): each category's own page first when it's a
/// page of its own (Home, Wi-Fi; not a category's list of pages), then its pages. Only the ones built: the others are
/// on their category's page as "Coming next" in the other look.
pub fn tab_pages(tab: usize) -> Vec<&'static Page> {
    let mut out: Vec<&'static Page> = Vec::new();
    let Some(t) = TABS.get(tab) else { return out };
    for cat in t.2.iter() {
        let landing = CATEGORIES.iter().find(|c| c.0 == *cat).and_then(|c| page(c.2));
        if let Some(l) = landing {
            if built(l.id) && !out.iter().any(|x| x.id == l.id) {
                out.push(l);
            }
        }
        for p in PAGES.iter().filter(|p| p.cat == *cat && !p.landing && !p.hidden && !p.window && p.parent.is_empty() && !p.live && built(p.id) && here(p.id)) {
            if !out.iter().any(|x| x.id == p.id) {
                out.push(p);
            }
        }
    }
    out
}

/// The page a page is listed under on the left (itself, or the page above it).
pub fn top_of(id: &str) -> &'static str {
    chain(id).first().map(|p| p.id).unwrap_or("home")
}

/// The page and the pages above it (its parent, then the parent's parent), for the title's path.
pub fn chain(id: &str) -> Vec<&'static Page> {
    let mut v = Vec::new();
    let mut cur = page(id);
    while let Some(p) = cur {
        if v.iter().any(|x: &&Page| x.id == p.id) {
            break;
        }
        v.push(p);
        cur = if p.parent.is_empty() { None } else { page(p.parent) };
    }
    v.reverse();
    v
}

/// What `hearth-settings PAGE` asks for: a page id, "page:part" (the part is the page's to use), or a word.
pub fn resolve(arg: &str) -> Option<(&'static str, String)> {
    let mut it = arg.splitn(2, ':');
    let id = it.next().unwrap_or("");
    let part = it.next().unwrap_or("").to_string();
    if let Some(p) = page(id) {
        return Some((p.id, part));
    }
    // An old name: what has it now
    if let Some((_, now)) = ALIASES.iter().find(|(old, _)| *old == id) {
        return page(now).map(|p| (p.id, part));
    }
    // An app with its own settings that isn't on this PC: Apps
    if OWN_APPS.iter().any(|x| x.0 == id) {
        return Some(("apps-home", part));
    }
    // A section's front page ("sec-system", cats/sections.rs; "sec-ai", cats/ai.rs).
    if let Some(sec) = crate::cats::sections::PAGES.iter().chain(crate::cats::ai::PAGES.iter()).find(|x| **x == id) {
        return Some((sec, part));
    }
    PAGES.iter().find(|p| p.words.split(' ').any(|w| w == id)).map(|p| (p.id, part))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_category_and_page_is_there() {
        // docs/mockups/settings-rework: 28 sections became 18
        assert_eq!(CATEGORIES.iter().map(|c| c.1).collect::<Vec<_>>(), ["Home", "System", "Bluetooth & devices", "Network & internet", "Personalization", "Apps", "Accounts", "Time & language", "Gaming & Game Mode", "Accessibility", "Privacy & security", "Updates", "Your devices", "Remote play", "AI", "Rooms", "Routines", "Home server", "Help"]);
        assert_eq!(HEARTH_CATS, ["link", "remote", "ai", "rooms", "routines", "hs", "help"]);
        for c in CATEGORIES {
            assert!(page(c.2).is_some(), "{} has no landing page {}", c.0, c.2);
        }
        for p in PAGES {
            assert!(CATEGORIES.iter().any(|c| c.0 == p.cat), "{} is in no category", p.id);
            assert!(p.parent.is_empty() || page(p.parent).is_some(), "{}'s parent {} isn't a page", p.id, p.parent);
        }
        assert_eq!(resolve("keyboard:osk").map(|r| r.0), Some("keyboard"));
        assert_eq!(chain("sound-apps").iter().map(|p| p.id).collect::<Vec<_>>(), vec!["sound", "sound-apps"]);
    }

    #[test]
    fn nothing_of_kde_or_kwin_is_left_but_what_works_here() {
        // The owner, Dec 22, 2026: "lots of stuff in it that should not" be. Deleted, not only hidden.
        assert!(!PAGES.iter().any(|p| p.id.starts_with("kwin-")));
        let kde: Vec<&str> = PAGES.iter().filter(|p| p.id.starts_with("kde-")).map(|p| p.id).collect();
        assert_eq!(kde.len(), 3, "{kde:?}");
        for (old, now) in [("kwin-effects", "windows"), ("couch-desk-away", "rooms"), ("player-count", "privacy"), ("gaming", "game-mode"), ("your-desktop", "desktop-layout"), ("mouse-buttons", "mouse")] {
            assert_eq!(resolve(old).map(|r| r.0), Some(now), "a link to {old} still opens something");
        }
    }

    #[test]
    fn pages_put_together_are_one_page() {
        let of = |id: &str| together(id).map(|h| parts_of(h).iter().map(|x| x.0).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(of("sound"), ["sound", "sound-speakers", "sound-apps", "push-to-talk", "sounds"]);
        assert_eq!(of("push-to-talk"), of("sound"), "a link to one part opens the page with that part open");
        assert_eq!(of("bluetooth").len(), 3);
        assert_eq!(of("printers").len(), 5);
        assert_eq!(of("region").len(), 5);
        assert_eq!(of("clipboard"), ["clipboard", "search"]);
        assert_eq!(of("sec-link")[..2], ["sec-link", "link"]);
        assert!(of("windows").contains(&"firebox"));
        assert!(together("wifi").is_none() && together("hs-shares").is_none());
        // about 70 rows to look through, not 150
        let rows = PAGES.iter().filter(|p| p.parent.is_empty() && !p.hidden && !p.window && !p.landing).count();
        assert!(rows < 60, "{rows}");
    }

    #[test]
    fn an_apps_settings_and_the_home_server_have_their_own_window() {
        assert_eq!(window_of("hs-backups"), Some("hs"));
        assert_eq!(window_of("cooler-screen"), Some("cooler-screen"));
        assert_eq!(window_of("hs-overview"), None, "Settings keeps one page: on or off, and Open");
        assert_eq!(window_of("sound"), None);
        assert!(OWN_APPS.iter().any(|a| a.0 == "trivet") && page("trivet").is_none());
    }

    #[test]
    fn every_page_of_mantels_settings_is_built() {
        let missing: Vec<&str> = PAGES.iter().filter(|p| !p.landing && !built(p.id)).map(|p| p.id).collect();
        assert!(missing.is_empty(), "pages not built yet: {missing:?}");
    }

    #[test]
    fn the_controller_looks_tabs() {
        assert_eq!(TABS.len(), 9);
        // Every category is in one tab.
        for c in CATEGORIES {
            assert_eq!(TABS.iter().filter(|t| t.2.contains(&c.0)).count(), 1, "{}", c.0);
        }
        assert_eq!(tab_of("quick"), 0);
        assert_eq!(TABS[tab_of("display")].0, "system");
        assert_eq!(TABS[tab_of("wifi")].0, "network");
        let sys: Vec<&str> = tab_pages(1).iter().map(|p| p.id).collect();
        assert!(sys.contains(&"display") && sys.contains(&"home"), "{sys:?}");
        assert!(!sys.contains(&"cooler-screen"), "an app's settings are behind its gear");
        assert!(!sys.contains(&"quick"));
        assert_eq!(top_of("sound-apps"), "sound");
    }
}
