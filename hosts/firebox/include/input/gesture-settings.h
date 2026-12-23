/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_GESTURE_SETTINGS_H
#define FIREBOX_GESTURE_SETTINGS_H

#include <stdbool.h>
#include <stdint.h>

/* What a swipe, a pinch or a corner of the screen can do */
enum gesture_action {
	GESTURE_APP = 0,         /* not Hearth's: the app under the pointer gets it */
	GESTURE_NONE,
	GESTURE_OVERVIEW,
	GESTURE_SHOW_DESKTOP,
	GESTURE_DESKTOPS,        /* follows the fingers */
	GESTURE_WINDOWS,         /* follows the fingers */
	GESTURE_ROOMS,
	GESTURE_APP_MENU,
	GESTURE_QUICK,
	GESTURE_NOTIFICATIONS,
	GESTURE_KEYBOARD,
	GESTURE_PLAY,
	GESTURE_LOCK,
	GESTURE_SCREEN_OFF,      /* corners only */
	GESTURE_START_APP,       /* corners only */
	GESTURE_ACTION_COUNT,
};

enum gesture_direction {
	GESTURE_UP = 0,
	GESTURE_DOWN,
	GESTURE_LEFT,
	GESTURE_RIGHT,
	GESTURE_DIRECTIONS,
};

enum hot_corner {
	CORNER_NONE = -1,
	CORNER_TOP_LEFT = 0,
	CORNER_TOP_RIGHT,
	CORNER_BOTTOM_LEFT,
	CORNER_BOTTOM_RIGHT,
	CORNER_COUNT,
};

struct gesture_settings {
	enum gesture_action swipe[2][GESTURE_DIRECTIONS]; /* three and four fingers */
	enum gesture_action pinch_in, pinch_out;          /* three or four fingers */
	bool touchscreen;
	enum gesture_action corner[CORNER_COUNT];
	char corner_app[CORNER_COUNT][160];               /* a desktop file's name, without .desktop */
	int corner_ms;
};

/** gesture_settings - what's set now; never NULL, the defaults without a file */
const struct gesture_settings *gesture_settings(void);

/** gestures_reload - read the settings (at the start and on --reconfigure) */
void gestures_reload(void);

/**
 * gesture_run - do an action that happens at once
 * @app: what GESTURE_START_APP starts, else NULL
 * GESTURE_DESKTOPS and GESTURE_WINDOWS follow the fingers: see swipe.c
 */
void gesture_run(enum gesture_action action, const char *app);

/**
 * gesture_activity - a key, a button, a movement or a touch
 * Turns the screens a corner turned off on again.
 */
void gesture_activity(void);

/** gesture_now_ms - the clock input events use */
uint32_t gesture_now_ms(void);

#endif /* FIREBOX_GESTURE_SETTINGS_H */
