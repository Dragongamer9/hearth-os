/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_WINDOW_PICK_H
#define FIREBOX_WINDOW_PICK_H

#include <stdbool.h>
#include <stdint.h>

struct keyboard;
struct wlr_keyboard_key_event;

/**
 * window_pick_add_key - Ctrl+Alt+Esc for it, unless the config has that key
 * Called when the config was read: a rc.xml older than this one doesn't say it.
 */
void window_pick_add_key(void);

/** window_pick_toggle - ask for a click on a window, or stop asking (SIGUSR1) */
void window_pick_toggle(void);

/** window_pick_cancel - stop asking, if it was */
void window_pick_cancel(void);

/** window_pick_button - returns true when the button picked, so nobody else gets it */
bool window_pick_button(uint32_t button, bool pressed);

/** window_pick_key - Esc cancels; returns true for that Esc */
bool window_pick_key(struct keyboard *keyboard, struct wlr_keyboard_key_event *event);

#endif /* FIREBOX_WINDOW_PICK_H */
