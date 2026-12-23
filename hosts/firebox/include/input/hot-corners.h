/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_HOT_CORNERS_H
#define FIREBOX_HOT_CORNERS_H

#include <stdbool.h>

/** hot_corners_reload - after gestures_reload() */
void hot_corners_reload(void);

/** hot_corners_moved - a mouse or touchpad moved the pointer */
void hot_corners_moved(void);

/** hot_corners_button - a click in a corner is a click, nothing else */
void hot_corners_button(bool pressed);

void hot_corners_finish(void);

#endif /* FIREBOX_HOT_CORNERS_H */
