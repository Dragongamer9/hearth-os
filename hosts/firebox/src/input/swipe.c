// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's touchpad gestures: what three- and four-finger swipes and pinches do
 * (gesture-settings.c has the settings). Desktops and the window switcher
 * follow the fingers; everything else happens once, as soon as the fingers have
 * gone far enough, or when they're lifted after a quick flick.
 *
 * A swipe is held back until it's clear which way it goes. If that way belongs
 * to the app (or nothing here is set for that many fingers), the app gets the
 * whole swipe as it always did. Two fingers are never looked at.
 *
 * There is no timer here: everything happens on an event from the touchpad.
 */
#include "input/swipe.h"
#include <math.h>
#include <wlr/types/wlr_pointer_gestures_v1.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include "config/rcxml.h"
#include "cycle.h"
#include "desktop-swipe.h"
#include "labwc.h"
#include "session-lock.h"

/* Distances are what the touchpad says a pointer would have moved */
#define DECIDE 16.0        /* which way it goes */
#define FAR 100.0          /* far enough for something that happens once */
#define DESKTOP 400.0      /* a whole desktop */
#define WINDOW 90.0        /* one window further in the switcher */
#define FLICK 30.0         /* a flick is at least this far, */
#define FLICK_SPEED 0.4    /* and this fast (distance per ms) when it ends */
#define PINCH_DECIDE 0.08
#define PINCH_IN 0.75
#define PINCH_OUT 1.35

enum state {
	IDLE = 0,
	DECIDING,        /* held back: not clear yet which way it goes */
	PASSING,         /* the app's */
	FOLLOWING,       /* desktops or windows, with the fingers */
	ONCE,            /* waiting to be far enough */
	DONE,            /* kept, and nothing more happens */
};

static struct {
	enum state state;
	uint32_t fingers;
	bool natural;
	bool sideways;
	enum gesture_direction direction;
	enum gesture_action action;
	double x, y;         /* from where it started */
	double speed;        /* along the way it goes */
	uint32_t last;
	bool both_ways;      /* the opposite way does the same, so it may turn round */
	int steps;           /* windows stepped over */
} swipe;

static struct {
	enum state state;
	uint32_t fingers;
	enum gesture_action action;
	double dx, dy, rotation;
	bool in;
} pinch;

/* While something else has the pointer, or the screen is locked, nothing starts */
static bool
free_to_start(struct seat *seat)
{
	return server.input_mode == LAB_INPUT_STATE_PASSTHROUGH
		&& !server.session_lock_manager->locked && !seat->drag.active;
}

static bool
is_continuous(enum gesture_action action)
{
	return action == GESTURE_DESKTOPS || action == GESTURE_WINDOWS;
}

static double
along(void)
{
	return swipe.sideways ? swipe.x : swipe.y;
}

/* 1 for right and down, -1 for left and up: the way it was decided */
static int
sign(void)
{
	return swipe.direction == GESTURE_RIGHT || swipe.direction == GESTURE_DOWN ? 1 : -1;
}

/* --------------------------------------------------- desktops and windows */

static void
follow_desktops(void)
{
	double moved = along();
	if (!swipe.both_ways && moved * sign() < 0) {
		moved = 0;
	}
	/* natural: the desktops go where the fingers go, so left brings the next one */
	desktop_swipe_update((swipe.natural ? -moved : moved) / DESKTOP);
}

static void
follow_windows(void)
{
	if (server.input_mode != LAB_INPUT_STATE_CYCLE) {
		/* the last window closed, or a click picked one */
		swipe.state = DONE;
		return;
	}
	/* the first window was picked when it started; the rest are WINDOW apart */
	int steps = (int)((along() - sign() * DECIDE) / WINDOW);
	while (swipe.steps < steps) {
		cycle_step(LAB_CYCLE_DIR_FORWARD);
		swipe.steps++;
	}
	while (swipe.steps > steps) {
		cycle_step(LAB_CYCLE_DIR_BACKWARD);
		swipe.steps--;
	}
}

/* The action is known: desktops and windows start to follow, the rest wait */
static void
start_action(void)
{
	swipe.state = swipe.action == GESTURE_NONE ? DONE : ONCE;
	if (swipe.action == GESTURE_DESKTOPS) {
		swipe.state = desktop_swipe_begin() ? FOLLOWING : DONE;
	} else if (swipe.action == GESTURE_WINDOWS) {
		struct cycle_filter filter = {
			.workspace = rc.window_switcher.workspace_filter,
			.output = CYCLE_OUTPUT_ALL,
			.app_id = CYCLE_APP_ID_ALL,
		};
		swipe.steps = 0;
		cycle_begin(sign() > 0 ? LAB_CYCLE_DIR_FORWARD
			: LAB_CYCLE_DIR_BACKWARD, filter);
		swipe.state = server.input_mode == LAB_INPUT_STATE_CYCLE
			? FOLLOWING : DONE;
	}
	if (swipe.state == FOLLOWING) {
		wlr_log(WLR_INFO, "firebox: %u fingers: %s", swipe.fingers,
			swipe.action == GESTURE_DESKTOPS ? "desktops" : "windows");
	}
}

/* Lets go of what follows the fingers */
static void
finish(bool commit)
{
	if (swipe.state == FOLLOWING) {
		if (swipe.action == GESTURE_DESKTOPS) {
			desktop_swipe_end(commit);
		} else if (server.input_mode == LAB_INPUT_STATE_CYCLE) {
			cycle_finish(/*switch_focus*/ commit);
		}
	}
	swipe.state = IDLE;
}

static void
decide(void)
{
	const struct gesture_settings *set = gesture_settings();
	const enum gesture_action *actions = set->swipe[swipe.fingers - 3];
	enum gesture_direction opposite;
	swipe.sideways = fabs(swipe.x) > fabs(swipe.y);
	if (swipe.sideways) {
		swipe.direction = swipe.x < 0 ? GESTURE_LEFT : GESTURE_RIGHT;
		opposite = swipe.x < 0 ? GESTURE_RIGHT : GESTURE_LEFT;
	} else {
		swipe.direction = swipe.y < 0 ? GESTURE_UP : GESTURE_DOWN;
		opposite = swipe.y < 0 ? GESTURE_DOWN : GESTURE_UP;
	}
	swipe.action = actions[swipe.direction];
	swipe.both_ways = is_continuous(swipe.action)
		&& actions[opposite] == swipe.action;
}

/* ------------------------------------------------------------------ swipes */

static void
begin(uint32_t fingers, bool natural, uint32_t time_msec)
{
	finish(/*commit*/ false);
	swipe.state = DECIDING;
	swipe.fingers = fingers;
	swipe.natural = natural;
	swipe.x = swipe.y = swipe.speed = 0;
	swipe.last = time_msec;
}

bool
swipe_begin(struct seat *seat, uint32_t fingers, bool natural, uint32_t time_msec)
{
	if ((fingers != 3 && fingers != 4) || !free_to_start(seat)) {
		finish(/*commit*/ false);
		return false;
	}
	const enum gesture_action *actions = gesture_settings()->swipe[fingers - 3];
	bool any = false;
	for (int i = 0; i < GESTURE_DIRECTIONS; i++) {
		any |= actions[i] != GESTURE_APP;
	}
	if (!any) {
		finish(/*commit*/ false);
		return false;
	}
	begin(fingers, natural, time_msec);
	return true;
}

bool
swipe_update(struct seat *seat, double dx, double dy, uint32_t time_msec)
{
	if (swipe.state == IDLE || swipe.state == PASSING) {
		return false;
	}
	swipe.x += dx;
	swipe.y += dy;
	if (server.session_lock_manager->locked && swipe.state != DONE) {
		finish(/*commit*/ false);
		swipe.state = DONE;
	}

	if (swipe.state == DECIDING) {
		if (hypot(swipe.x, swipe.y) < DECIDE) {
			swipe.last = time_msec;
			return true;
		}
		decide();
		if (swipe.action == GESTURE_APP) {
			swipe.state = PASSING;
			wlr_pointer_gestures_v1_send_swipe_begin(seat->pointer_gestures,
				seat->wlr_seat, time_msec, swipe.fingers);
			wlr_pointer_gestures_v1_send_swipe_update(seat->pointer_gestures,
				seat->wlr_seat, time_msec, swipe.x, swipe.y);
			return true;
		}
		start_action();
	}

	uint32_t took = time_msec - swipe.last;
	if (took > 0 && took < 1000) {
		double now = (swipe.sideways ? dx : dy) / took;
		swipe.speed = swipe.speed * 0.4 + now * 0.6;
	}
	swipe.last = time_msec;

	if (swipe.state == FOLLOWING && swipe.action == GESTURE_DESKTOPS) {
		follow_desktops();
	} else if (swipe.state == FOLLOWING) {
		follow_windows();
	} else if (swipe.state == ONCE && along() * sign() >= FAR) {
		swipe.state = DONE;
		gesture_run(swipe.action, NULL);
	}
	return true;
}

bool
swipe_end(struct seat *seat, bool cancelled, uint32_t time_msec)
{
	if (swipe.state == IDLE) {
		return false;
	}
	if (swipe.state == PASSING) {
		swipe.state = IDLE;
		return false;
	}
	/* fingers that rested before they were lifted don't flick */
	double speed = time_msec - swipe.last > 100 ? 0 : swipe.speed;
	double moved = along();
	bool flick = fabs(moved) >= FLICK && fabs(speed) >= FLICK_SPEED
		&& (speed > 0) == (moved > 0);
	if (swipe.state == ONCE && !cancelled && flick && moved * sign() > 0) {
		swipe.state = IDLE;
		gesture_run(swipe.action, NULL);
		return true;
	}
	bool commit = !cancelled;
	if (swipe.action == GESTURE_DESKTOPS && commit) {
		bool going_back = fabs(speed) >= FLICK_SPEED && (speed > 0) != (moved > 0);
		commit = flick || (fabs(moved) >= DESKTOP / 2 && !going_back);
	}
	finish(commit);
	return true;
}

bool
swipe_touch(struct seat *seat, uint32_t fingers,
	enum gesture_direction direction, uint32_t time_msec)
{
	if ((fingers != 3 && fingers != 4) || !free_to_start(seat)) {
		return false;
	}
	enum gesture_action action = gesture_settings()->swipe[fingers - 3][direction];
	if (action == GESTURE_APP || action == GESTURE_NONE) {
		return false;
	}
	/* on a screen what's under the fingers always goes with them */
	begin(fingers, /*natural*/ true, time_msec);
	return true;
}

/* ----------------------------------------------------------------- pinches */

bool
pinch_begin(struct seat *seat, uint32_t fingers, uint32_t time_msec)
{
	const struct gesture_settings *set = gesture_settings();
	pinch.state = IDLE;
	if (fingers < 3 || !free_to_start(seat)
			|| (set->pinch_in == GESTURE_APP && set->pinch_out == GESTURE_APP)) {
		return false;
	}
	pinch.state = DECIDING;
	pinch.fingers = fingers;
	pinch.dx = pinch.dy = pinch.rotation = 0;
	return true;
}

bool
pinch_update(struct seat *seat, double dx, double dy, double scale,
	double rotation, uint32_t time_msec)
{
	if (pinch.state == IDLE || pinch.state == PASSING) {
		return false;
	}
	pinch.dx += dx;
	pinch.dy += dy;
	pinch.rotation += rotation;
	if (server.session_lock_manager->locked) {
		pinch.state = DONE;
	}
	if (pinch.state == DECIDING) {
		if (fabs(scale - 1.0) < PINCH_DECIDE) {
			return true;
		}
		const struct gesture_settings *set = gesture_settings();
		pinch.in = scale < 1.0;
		pinch.action = pinch.in ? set->pinch_in : set->pinch_out;
		if (pinch.action == GESTURE_APP) {
			pinch.state = PASSING;
			wlr_pointer_gestures_v1_send_pinch_begin(seat->pointer_gestures,
				seat->wlr_seat, time_msec, pinch.fingers);
			wlr_pointer_gestures_v1_send_pinch_update(seat->pointer_gestures,
				seat->wlr_seat, time_msec, pinch.dx, pinch.dy, scale,
				pinch.rotation);
			return true;
		}
		/* nothing for a pinch follows the fingers */
		pinch.state = pinch.action == GESTURE_NONE
			|| is_continuous(pinch.action) ? DONE : ONCE;
	}
	if (pinch.state == ONCE && (pinch.in ? scale <= PINCH_IN : scale >= PINCH_OUT)) {
		pinch.state = DONE;
		gesture_run(pinch.action, NULL);
	}
	return true;
}

bool
pinch_end(struct seat *seat, bool cancelled, uint32_t time_msec)
{
	bool ours = pinch.state != IDLE && pinch.state != PASSING;
	pinch.state = IDLE;
	return ours;
}
