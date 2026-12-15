/* SPDX-License-Identifier: GPL-2.0-only */
/* Firebox: where each window is, for Hearth Pilot (src/hearth-windows.c). */
#ifndef HEARTH_WINDOWS_H
#define HEARTH_WINDOWS_H

#include <stdbool.h>

/* Something about the windows changed (moved, sized, shown, hidden, focused, renamed): the file is written again a
 * tenth of a second later, once, however many changes came in between. */
void hearth_windows_changed(void);

/* Stopping Hearth Pilot with your own hands (its checklist lines 25 and 26): while it works it leaves
 * $XDG_RUNTIME_DIR/hearth-pilot-working, and then Esc pressed twice on a real keyboard, or a real mouse or touchpad
 * moved, writes $XDG_RUNTIME_DIR/hearth-pilot-stop. Nothing is taken from the apps: the keys and moves go on as
 * always. Its own virtual pointer is absolute and its keys come from a virtual keyboard, so they never count. */
void hearth_pilot_key(unsigned int keycode, bool pressed, bool is_virtual);
void hearth_pilot_motion(double dx, double dy);

#endif
