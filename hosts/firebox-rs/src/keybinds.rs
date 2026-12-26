//! Keys as rc.xml writes them ("W-C-Left"), and what a key does (config.rs has the list from rc.xml). One place decides
//! for every keyboard: a real one (input_handler.rs) and a program that types (virtual_keyboard.rs: wtype, the
//! on-screen keyboard), so both do the same.

use std::collections::HashSet;

use smithay::input::keyboard::{xkb, Keysym, ModifiersState};

use crate::{actions::Action, config::Config};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub logo: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Mod3 and Mod5, for the few who have them
    pub hyper: bool,
    pub meta: bool,
}

impl Mods {
    pub fn of(m: &ModifiersState) -> Mods {
        Mods { logo: m.logo, ctrl: m.ctrl, alt: m.alt, shift: m.shift, hyper: false, meta: false }
    }
    /// One modifier's name; false when it isn't one.
    pub fn add(&mut self, name: &str) -> bool {
        match name {
            "W" | "Super" | "Mod4" | "Logo" => self.logo = true,
            "C" | "Ctrl" | "Control" => self.ctrl = true,
            "A" | "Alt" | "Mod1" => self.alt = true,
            "S" | "Shift" => self.shift = true,
            "H" | "Mod3" => self.hyper = true,
            "M" | "Mod5" => self.meta = true,
            _ => return false,
        }
        true
    }
}

fn keysym(name: &str) -> Option<Keysym> {
    let k = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
    let k = if k.raw() == 0 { xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE) } else { k };
    if k.raw() != 0 {
        return Some(k);
    }
    // any single character: "é", "/"
    let mut c = name.chars();
    match (c.next(), c.next()) {
        (Some(c), None) => Some(xkb::utf32_to_keysym(c as u32)).filter(|k| k.raw() != 0),
        _ => None,
    }
}

/// "W-C-A-S-name" (Super, Mod4, Ctrl, Alt, Shift spelled out work too).
pub fn parse_key(spec: &str) -> Option<(Mods, Keysym)> {
    let mut mods = Mods::default();
    let mut parts: Vec<&str> = spec.trim().split('-').collect();
    let name = parts.pop().filter(|n| !n.is_empty())?;
    if !parts.iter().all(|p| mods.add(p)) {
        return None;
    }
    Some((mods, keysym(name)?))
}

/// Switching to another console with Ctrl+Alt+F1..F12: always there, whatever rc.xml says.
pub fn console(key: Keysym) -> Option<i32> {
    let raw = key.raw();
    (xkb::keysyms::KEY_XF86Switch_VT_1..=xkb::keysyms::KEY_XF86Switch_VT_12)
        .contains(&raw)
        .then(|| (raw - xkb::keysyms::KEY_XF86Switch_VT_1 + 1) as i32)
}

fn is_modifier(k: Keysym) -> bool {
    (xkb::keysyms::KEY_Shift_L..=xkb::keysyms::KEY_Hyper_R).contains(&k.raw())
}

/// What one keyboard has going on between a key's press and its release.
#[derive(Debug, Clone, Default)]
pub struct Held {
    /// Keys whose press was a shortcut: the app never saw it, so it doesn't get the release either.
    swallowed: HashSet<u32>,
    /// A modifier pressed with nothing else since: its onRelease binding (Super: the launcher).
    alone: Option<Keysym>,
    /// Keys whose release has a binding of its own, and that binding's actions (push to talk).
    on_release: Vec<(u32, Vec<Action>)>,
}

/// What to do with a key.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Decision {
    /// The app in front gets it.
    pub forward: bool,
    pub actions: Vec<Action>,
}

/// Around the key: what else decides.
#[derive(Debug, Clone, Copy, Default)]
pub struct When {
    pub locked: bool,
    /// The app asked for every key (a virtual machine, remote desktop), or ToggleKeybinds is on for it.
    pub inhibited: bool,
}

impl Held {
    /// Something else happened (a click): Super isn't alone any more.
    pub fn interrupted(&mut self) {
        self.alone = None;
    }

    /// A key went down (`pressed`) or up. `code` is the key itself, `raw` what it says without modifiers, `typed` with.
    pub fn key(&mut self, c: &Config, code: u32, pressed: bool, mods: Mods, raw: Keysym, typed: Keysym, when: When) -> Decision {
        if pressed {
            self.alone = is_modifier(raw).then_some(raw);
            if let Some(n) = console(typed) {
                self.swallowed.insert(code);
                return Decision { forward: false, actions: vec![Action::VtSwitch(n)] };
            }
            let usable = |allow_when_locked: bool, override_inhibition: bool| {
                (!when.locked || allow_when_locked) && (!when.inhibited || override_inhibition)
            };
            let down = c.key(mods, raw, typed, false).filter(|b| usable(b.allow_when_locked, b.override_inhibition));
            let up = c
                .key(mods, raw, typed, true)
                .filter(|b| !is_modifier(b.key) && usable(b.allow_when_locked, b.override_inhibition));
            if let Some(up) = up {
                self.on_release.retain(|(k, _)| *k != code);
                self.on_release.push((code, up.actions.clone()));
            }
            if down.is_some() || up.is_some() {
                self.swallowed.insert(code);
                return Decision { forward: false, actions: down.map(|b| b.actions.clone()).unwrap_or_default() };
            }
            return Decision { forward: true, actions: Vec::new() };
        }
        let mut actions = Vec::new();
        if self.alone.take() == Some(raw) && !when.locked {
            // Super let go on its own: while it was down nothing else was pressed
            if let Some(b) = c.keys.iter().find(|b| b.on_release && b.key == raw) {
                if !when.inhibited || b.override_inhibition {
                    actions = b.actions.clone();
                }
            }
        }
        if let Some(i) = self.on_release.iter().position(|(k, _)| *k == code) {
            actions.extend(self.on_release.remove(i).1);
        }
        Decision { forward: !self.swallowed.remove(&code), actions }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf() -> Config {
        crate::config::parse(
            "<labwc_config><keyboard>
             <keybind key='Super_L' onRelease='yes'><action name='Execute' command='launcher'/></keybind>
             <keybind key='W-q'><action name='Close'/></keybind>
             <keybind key='F9'><action name='Execute' command='down'/></keybind>
             <keybind key='F9' onRelease='yes'><action name='Execute' command='up'/></keybind>
             <keybind key='XF86AudioMute' allowWhenLocked='yes'><action name='Execute' command='mute'/></keybind>
             </keyboard></labwc_config>",
        )
        .unwrap()
    }
    fn run(c: &str) -> Vec<Action> {
        vec![Action::Execute(c.into())]
    }

    #[test]
    fn key_specs() {
        let (m, k) = parse_key("C-A-t").unwrap();
        assert!(m.ctrl && m.alt && !m.logo && !m.shift);
        assert_eq!(k, Keysym::t);
        assert_eq!(parse_key("W-Next").unwrap().1, Keysym::Next);
        assert!(parse_key("Q-x").is_none());
        assert!(parse_key("W-nosuchkeyname").is_none());
        assert!(parse_key("W-").is_none());
    }

    #[test]
    fn super_alone_opens_the_launcher_but_not_after_a_shortcut() {
        let (c, mut h, w) = (conf(), Held::default(), When::default());
        let none = Mods::default();
        let logo = Mods { logo: true, ..none };
        let sup = Keysym::Super_L;
        assert!(h.key(&c, 133, true, none, sup, sup, w).forward);
        let up = h.key(&c, 133, false, logo, sup, sup, w);
        assert_eq!((up.forward, up.actions), (true, run("launcher")));
        h.key(&c, 133, true, none, sup, sup, w);
        assert_eq!(h.key(&c, 24, true, logo, Keysym::q, Keysym::q, w), Decision { forward: false, actions: vec![Action::Close] });
        // the app never saw q go down, so it doesn't see it come up
        assert_eq!(h.key(&c, 24, false, logo, Keysym::q, Keysym::q, w), Decision::default());
        assert!(h.key(&c, 133, false, logo, sup, sup, w).actions.is_empty());
        h.key(&c, 133, true, none, sup, sup, w);
        h.interrupted();
        assert!(h.key(&c, 133, false, logo, sup, sup, w).actions.is_empty());
    }

    #[test]
    fn push_to_talk_runs_both() {
        let (c, mut h, w) = (conf(), Held::default(), When::default());
        let f9 = Keysym::F9;
        assert_eq!(h.key(&c, 75, true, Mods::default(), f9, f9, w).actions, run("down"));
        assert_eq!(h.key(&c, 75, false, Mods::default(), f9, f9, w), Decision { forward: false, actions: run("up") });
    }

    #[test]
    fn locked_only_what_is_allowed() {
        let (c, mut h) = (conf(), Held::default());
        let w = When { locked: true, inhibited: false };
        let logo = Mods { logo: true, ..Mods::default() };
        assert!(h.key(&c, 24, true, logo, Keysym::q, Keysym::q, w).forward);
        let mute = Keysym::XF86_AudioMute;
        assert_eq!(h.key(&c, 121, true, Mods::default(), mute, mute, w).actions, run("mute"));
        h.key(&c, 133, true, Mods::default(), Keysym::Super_L, Keysym::Super_L, w);
        assert!(h.key(&c, 133, false, logo, Keysym::Super_L, Keysym::Super_L, w).actions.is_empty());
        let vt = Keysym::XF86_Switch_VT_3;
        assert_eq!(h.key(&c, 69, true, Mods::default(), Keysym::F3, vt, w).actions, vec![Action::VtSwitch(3)]);
    }
}
