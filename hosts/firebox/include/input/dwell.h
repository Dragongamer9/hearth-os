/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_DWELL_H
#define FIREBOX_DWELL_H

#include <stdbool.h>

struct keyboard;
struct wlr_keyboard_key_event;

/** dwell_reload - read the settings (at the start and on --reconfigure) */
void dwell_reload(void);

/** dwell_moved - a mouse or touchpad moved the pointer */
void dwell_moved(void);

/** dwell_button - a real button was pressed or let go: no click by itself there */
void dwell_button(bool pressed);

/**
 * dwell_key - Esc while the ring fills stops it
 * Returns true when the key was that Esc (its press and its release), which
 * apps and shortcuts don't get.
 */
bool dwell_key(struct keyboard *keyboard, struct wlr_keyboard_key_event *event);

#endif /* FIREBOX_DWELL_H */
