/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_DESKTOP_SWIPE_H
#define FIREBOX_DESKTOP_SWIPE_H

#include <stdbool.h>

/*
 * The one place fingers switch desktops. swipe.c calls begin once, update as
 * the fingers move and end once; what is shown in between is up to
 * desktop-swipe.c. By itself it shows nothing and switches at the end, so an
 * animation only has to fill in these three functions.
 *
 * progress runs from -1 (the desktop before, fully) through 0 (the one you're
 * on) to 1 (the one after, fully).
 */

/** desktop_swipe_begin - false when there is nothing to switch now */
bool desktop_swipe_begin(void);

/** desktop_swipe_update - where the fingers are; does nothing outside a swipe */
void desktop_swipe_update(double progress);

/**
 * desktop_swipe_end - the fingers were lifted
 * @commit: true switches to the desktop on the side of the last progress,
 *          false stays on this one. No desktop on that side also stays.
 */
void desktop_swipe_end(bool commit);

#endif /* FIREBOX_DESKTOP_SWIPE_H */
