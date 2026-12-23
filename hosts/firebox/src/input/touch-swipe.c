// SPDX-License-Identifier: GPL-2.0-only
/*
 * Three- and four-finger swipes on a touchscreen, with the touchpad's actions
 * (Settings > Bluetooth & devices > Mouse & touchpad). The app under the
 * fingers keeps getting them until all of them have moved the same way far
 * enough; then its touches are cancelled and the rest is a swipe. Fingers that
 * spread, turn or type never count, and neither does anything over a
 * full-screen window. Mantel's swipes in from an edge use one finger and aren't
 * touched.
 */
#include "input/touch-swipe.h"
#include <math.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_touch.h>
#include "input/gesture-settings.h"
#include "input/swipe.h"
#include "labwc.h"
#include "view.h"

#define MOST 10
#define TOGETHER 40.0      /* how far each finger moves before it's a swipe */

static struct {
	int32_t id;
	double x0, y0, x, y;
} fingers[MOST];
static int count;

static enum {
	WATCHING = 0,
	TAKEN,          /* a swipe: all touches are Hearth's until the last is lifted */
	LEFT_ALONE,     /* the app's until the last is lifted */
} state;

static struct wl_listener on_cancel;

static int
find(int32_t id)
{
	for (int i = 0; i < count; i++) {
		if (fingers[i].id == id) {
			return i;
		}
	}
	return -1;
}

static void
middle(double *dx, double *dy)
{
	*dx = *dy = 0;
	for (int i = 0; i < count; i++) {
		*dx += (fingers[i].x - fingers[i].x0) / count;
		*dy += (fingers[i].y - fingers[i].y0) / count;
	}
}

/* Did they all go the same way? */
static bool
together(enum gesture_direction *direction)
{
	double dx, dy;
	middle(&dx, &dy);
	bool sideways = fabs(dx) > fabs(dy);
	int sign = (sideways ? dx : dy) < 0 ? -1 : 1;
	for (int i = 0; i < count; i++) {
		double mx = fingers[i].x - fingers[i].x0, my = fingers[i].y - fingers[i].y0;
		double along = (sideways ? mx : my) * sign, across = fabs(sideways ? my : mx);
		if (along < TOGETHER || across > along * 0.7) {
			return false;
		}
	}
	*direction = sideways ? (sign < 0 ? GESTURE_LEFT : GESTURE_RIGHT)
		: (sign < 0 ? GESTURE_UP : GESTURE_DOWN);
	return true;
}

bool
touch_swipe_down(struct seat *seat, int32_t id, double x, double y)
{
	if (count == 0) {
		bool full_screen = server.active_view && server.active_view->fullscreen;
		state = gesture_settings()->touchscreen && !full_screen
			? WATCHING : LEFT_ALONE;
	}
	int i = find(id);
	if (i < 0) {
		if (count == MOST) {
			return state == TAKEN;
		}
		i = count++;
	}
	fingers[i].id = id;
	fingers[i].x0 = fingers[i].x = x;
	fingers[i].y0 = fingers[i].y = y;
	return state == TAKEN;
}

bool
touch_swipe_motion(struct seat *seat, int32_t id, double x, double y,
	uint32_t time_msec)
{
	int i = find(id);
	if (i < 0) {
		return false;
	}
	double was_x = fingers[i].x, was_y = fingers[i].y;
	fingers[i].x = x;
	fingers[i].y = y;
	if (state == TAKEN) {
		swipe_update(seat, (x - was_x) / count, (y - was_y) / count, time_msec);
		return true;
	}
	enum gesture_direction direction;
	if (state != WATCHING || count < 3 || !together(&direction)) {
		return false;
	}
	if (count > 4 || !swipe_touch(seat, count, direction, time_msec)) {
		state = LEFT_ALONE;
		return false;
	}
	if (!touch_cancel_apps(seat)) {
		swipe_end(seat, /*cancelled*/ true, time_msec);
		state = LEFT_ALONE;
		return false;
	}
	state = TAKEN;
	double dx, dy;
	middle(&dx, &dy);
	swipe_update(seat, dx, dy, time_msec);
	return true;
}

bool
touch_swipe_up(struct seat *seat, int32_t id, uint32_t time_msec)
{
	int i = find(id);
	bool ours = state == TAKEN;
	if (i >= 0) {
		if (ours) {
			/* over when the first finger is lifted */
			swipe_end(seat, /*cancelled*/ false, time_msec);
		}
		fingers[i] = fingers[--count];
		if (count == 0) {
			state = WATCHING;
		}
	}
	return ours;
}

/* The touchscreen took a touch back (a palm) */
static void
handle_cancel(struct wl_listener *listener, void *data)
{
	struct wlr_touch_cancel_event *event = data;
	int i = find(event->touch_id);
	if (i < 0) {
		return;
	}
	if (state == TAKEN) {
		swipe_end(&server.seat, /*cancelled*/ true, event->time_msec);
	}
	fingers[i] = fingers[--count];
	if (count == 0) {
		state = WATCHING;
	}
}

void
touch_swipe_init(struct seat *seat)
{
	on_cancel.notify = handle_cancel;
	wl_signal_add(&seat->cursor->events.touch_cancel, &on_cancel);
}

void
touch_swipe_finish(void)
{
	wl_list_remove(&on_cancel.link);
}
