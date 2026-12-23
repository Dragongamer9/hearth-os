/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_MOUSE_BUTTONS_H
#define FIREBOX_MOUSE_BUTTONS_H

#include <stdbool.h>
#include <stdint.h>

/** mouse_buttons_reload - read the settings (at the start and on --reconfigure) */
void mouse_buttons_reload(void);

/**
 * mouse_buttons_handle - a mouse's middle or extra button with another job
 * Returns true when the button did its other job (or nothing, as chosen) and
 * must not be handled as itself. Left and right always return false.
 */
bool mouse_buttons_handle(uint32_t button, bool pressed, uint32_t time_msec);

#endif /* FIREBOX_MOUSE_BUTTONS_H */
