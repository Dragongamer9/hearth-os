/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_TOUCH_SWIPE_H
#define FIREBOX_TOUCH_SWIPE_H

#include <stdbool.h>
#include <stdint.h>

struct seat;

void touch_swipe_init(struct seat *seat);
void touch_swipe_finish(void);

/*
 * Three or four fingers moving together on a touchscreen (swipe.c does the
 * rest). Until they clearly do, the app gets every touch as usual. Positions
 * are on the desktop. Each returns true when the event is Hearth's.
 */
bool touch_swipe_down(struct seat *seat, int32_t id, double x, double y);
bool touch_swipe_motion(struct seat *seat, int32_t id, double x, double y,
	uint32_t time_msec);
bool touch_swipe_up(struct seat *seat, int32_t id, uint32_t time_msec);

/**
 * touch_cancel_apps - take every touch back from the apps that have them
 * Returns false, and changes nothing, when one isn't an app's (a title bar).
 * In touch.c, which knows the touches.
 */
bool touch_cancel_apps(struct seat *seat);

#endif /* FIREBOX_TOUCH_SWIPE_H */
