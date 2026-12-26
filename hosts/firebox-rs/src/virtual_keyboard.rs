//! Programs that type (zwp_virtual_keyboard_v1: wtype, Hearth's on-screen keyboard, remote desktop). Smithay hands their
//! keys straight to the app in front; on today's Firebox they are keys like any other, so Mantel's own shortcuts work
//! from them (the taskbar's "Move to desktop" and the snap layouts press keys that way). Here each key is looked at
//! first, with the keymap the program brought, and only what isn't a shortcut goes on to Smithay and the app.

use std::collections::HashMap;

use smithay::{
    input::keyboard::{xkb, Keysym, ModifiersState},
    reexports::{
        wayland_protocols_misc::zwp_virtual_keyboard_v1::server::zwp_virtual_keyboard_v1::{self, ZwpVirtualKeyboardV1},
        wayland_server::{
            backend::{ClientId, ObjectId},
            Client, DataInit, Dispatch, DisplayHandle, Resource,
        },
    },
    wayland::virtual_keyboard::{VirtualKeyboardManagerState, VirtualKeyboardUserData},
};

use crate::{
    keybinds::{Held, Mods},
    state::{Backend, HearthState},
};

struct One {
    state: xkb::State,
    keymap: xkb::Keymap,
    held: Held,
}

/// Each program's keyboard: its own keymap and modifiers.
#[derive(Default)]
pub struct VirtualKeyboards(HashMap<ObjectId, One>);

impl std::fmt::Debug for VirtualKeyboards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VirtualKeyboards({})", self.0.len())
    }
}

fn read_keymap(fd: std::os::fd::OwnedFd, size: usize) -> Option<xkb::Keymap> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    // Safety: the file is mapped privately and only read while it's compiled here, as Smithay does with its own copy.
    unsafe {
        xkb::Keymap::new_from_fd(&context, fd, size, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS)
            .ok()
            .flatten()
    }
}

impl<B: Backend + 'static> Dispatch<ZwpVirtualKeyboardV1, VirtualKeyboardUserData<Self>> for HearthState<B> {
    fn request(
        state: &mut Self,
        client: &Client,
        keyboard: &ZwpVirtualKeyboardV1,
        request: zwp_virtual_keyboard_v1::Request,
        data: &VirtualKeyboardUserData<Self>,
        dh: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        use zwp_virtual_keyboard_v1::Request;
        match &request {
            Request::Keymap { format: 1, fd, size } => {
                if let Some(keymap) = fd.try_clone().ok().and_then(|fd| read_keymap(fd, *size as usize)) {
                    let held = state.virtual_keyboards.0.remove(&keyboard.id()).map(|k| k.held).unwrap_or_default();
                    state.virtual_keyboards.0.insert(keyboard.id(), One { state: xkb::State::new(&keymap), keymap, held });
                }
            }
            Request::Modifiers { mods_depressed, mods_latched, mods_locked, group } => {
                if let Some(k) = state.virtual_keyboards.0.get_mut(&keyboard.id()) {
                    k.state.update_mask(*mods_depressed, *mods_latched, *mods_locked, 0, 0, *group);
                }
            }
            Request::Key { key, state: down, .. } => {
                state.idle_notifier_state.notify_activity(&state.seat.clone());
                let pressed = *down == 1;
                if let Some(mut k) = state.virtual_keyboards.0.remove(&keyboard.id()) {
                    let code = xkb::Keycode::new(key + 8);
                    let typed = k.state.key_get_one_sym(code);
                    let layout = k.state.key_get_layout(code);
                    let raw = k.keymap.key_get_syms_by_level(code, layout, 0).first().copied().unwrap_or(typed);
                    let mut mods = ModifiersState::default();
                    mods.update_with(&k.state);
                    let forward = state.key_decided(&mut k.held, *key, pressed, Mods::of(&mods), raw, typed);
                    state.virtual_keyboards.0.insert(keyboard.id(), k);
                    if !forward {
                        return;
                    }
                }
            }
            _ => {}
        }
        <VirtualKeyboardManagerState as Dispatch<ZwpVirtualKeyboardV1, VirtualKeyboardUserData<Self>, Self>>::request(
            state, client, keyboard, request, data, dh, data_init,
        );
    }

    fn destroyed(state: &mut Self, _client: ClientId, keyboard: &ZwpVirtualKeyboardV1, _data: &VirtualKeyboardUserData<Self>) {
        state.virtual_keyboards.0.remove(&keyboard.id());
    }
}

impl<B: Backend + 'static> HearthState<B> {
    /// Looks a key up, does what it says, and answers whether the app in front gets it.
    pub fn key_decided(&mut self, held: &mut Held, code: u32, pressed: bool, mods: Mods, raw: Keysym, typed: Keysym) -> bool {
        if self.lock.locked {
            self.enforce_lock_focus();
            // the lock screen went away: the built-in prompt gets the typing
            if crate::keybinds::console(typed).is_none() && self.lock_prompt_key(typed, pressed) {
                return false;
            }
        } else if pressed {
            self.focus_exclusive_layer();
        }
        let when = crate::keybinds::When { locked: self.lock.locked, inhibited: self.shortcuts_inhibited() };
        let config = self.config.clone();
        let decision = held.key(&config, code, pressed, mods, raw, typed, when);
        for a in &decision.actions {
            self.run_action(a);
        }
        decision.forward
    }
}
