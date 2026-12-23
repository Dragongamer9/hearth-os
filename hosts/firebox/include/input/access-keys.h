/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_ACCESS_KEYS_H
#define FIREBOX_ACCESS_KEYS_H

#include <stdbool.h>
#include <stdint.h>

struct keyboard;
struct seat;
struct wlr_keyboard_key_event;

/**
 * access_keys_filter - sticky, slow, bounce, toggle and mouse keys (Hearth)
 * Called first for every key. Returns true when the key stops here: it's one
 * the person didn't mean, one that isn't held long enough yet, or a number
 * pad key that moves the pointer.
 */
bool access_keys_filter(struct keyboard *keyboard,
	struct wlr_keyboard_key_event *event);

/** access_keys_done - called after a key that wasn't stopped was handled */
void access_keys_done(struct keyboard *keyboard,
	struct wlr_keyboard_key_event *event);

/** access_keys_modifiers - modifiers held by sticky keys (WLR_MODIFIER_*) */
uint32_t access_keys_modifiers(void);

/** access_keys_reload - read the settings (at the start and on --reconfigure) */
void access_keys_reload(void);

/** access_keys_forget - a keyboard goes away */
void access_keys_forget(struct keyboard *keyboard);

/* keyboard.c: a key as if it was pressed or let go now, past the filter */
void keyboard_handle_key(struct keyboard *keyboard,
	struct wlr_keyboard_key_event *event);
/* keyboard.c: the modifiers again, to the focused app */
void keyboard_send_modifiers(struct keyboard *keyboard);

#endif /* FIREBOX_ACCESS_KEYS_H */
