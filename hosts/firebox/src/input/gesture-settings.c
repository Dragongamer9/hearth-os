// SPDX-License-Identifier: GPL-2.0-only
/*
 * What touchpad gestures and the screen's corners do (Settings > Bluetooth &
 * devices > Mouse & touchpad, and Personalization > Windows & desktops).
 * hearth-gestures writes ~/.config/nimbus/gestures.json, one flat list of
 * names; a missing one is the default below, and a damaged file changes nothing.
 *
 * Most actions belong to Mantel, which is asked the way its keys ask it
 * (hearth-mantel-ipc). Two know what's on the screen already ("gestures"); a
 * Mantel without them gets the plain call.
 */
#define _POSIX_C_SOURCE 200809L
#include "input/gesture-settings.h"
#include <assert.h>
#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/log.h>
#include "common/macros.h"
#include "common/spawn.h"
#include "input/cursor.h"
#include "labwc.h"
#include "output.h"
#include "output-state.h"

#define IPC "hearth-mantel-ipc call "

static const struct {
	const char *name;
	const char *command;
} actions[] = {
	[GESTURE_APP] = { "app", NULL },
	[GESTURE_NONE] = { "none", NULL },
	[GESTURE_OVERVIEW] = { "overview",
		"sh -c '" IPC "gestures overview || " IPC "overview toggle'" },
	[GESTURE_SHOW_DESKTOP] = { "show_desktop",
		"sh -c '" IPC "gestures desktop || " IPC "taskbar showDesktop'" },
	[GESTURE_DESKTOPS] = { "desktops", NULL },
	[GESTURE_WINDOWS] = { "windows", NULL },
	[GESTURE_ROOMS] = { "rooms", IPC "activities switcher" },
	[GESTURE_APP_MENU] = { "app_menu", IPC "launcher toggle" },
	[GESTURE_QUICK] = { "quick", IPC "quick toggle" },
	[GESTURE_NOTIFICATIONS] = { "notifications", IPC "calendar toggle" },
	[GESTURE_KEYBOARD] = { "keyboard",
		"sh -c '" IPC "gestures keyboard || " IPC "keyboard open'" },
	[GESTURE_PLAY] = { "play", IPC "media playPause" },
	[GESTURE_LOCK] = { "lock", IPC "lock lock" },
	/* the same as Settings > Power's, which leaves a cooler's little screen on */
	[GESTURE_SCREEN_OFF] = { "screen_off",
		"sh -c 'd=$(head -c 4096 \"$XDG_RUNTIME_DIR/hearth-mantel-shell\" 2>/dev/null); "
		"[ -f \"$d/hearth-screen-power\" ] || d=\"${NIMBUS_SHARE:-/usr/share/nimbus}/desktop/shell\"; "
		"exec sh \"$d/hearth-screen-power\" off'" },
	[GESTURE_START_APP] = { "start_app", NULL },
};
static_assert(ARRAY_SIZE(actions) == GESTURE_ACTION_COUNT, "an action has no name");

static const struct gesture_settings defaults = {
	.swipe = {
		{ GESTURE_OVERVIEW, GESTURE_SHOW_DESKTOP, GESTURE_DESKTOPS, GESTURE_DESKTOPS },
		{ GESTURE_ROOMS, GESTURE_NONE, GESTURE_WINDOWS, GESTURE_WINDOWS },
	},
	.pinch_in = GESTURE_APP,
	.pinch_out = GESTURE_APP,
	.touchscreen = true,
	.corner = { GESTURE_NONE, GESTURE_NONE, GESTURE_NONE, GESTURE_NONE },
	.corner_ms = 250,
};

static struct gesture_settings set;
static bool loaded;

/* the screens a corner turned off, until they're on again */
static struct {
	bool waiting, lighting;
	uint32_t since;
	char name[16][64];
	int count;
} dark;

uint32_t
gesture_now_ms(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return (uint32_t)(t.tv_sec * 1000 + t.tv_nsec / 1000000);
}

const struct gesture_settings *
gesture_settings(void)
{
	return loaded ? &set : &defaults;
}

/* The value after "KEY": in the flat settings file, or NULL */
static const char *
value_of(const char *text, const char *key)
{
	char quoted[64];
	int len = snprintf(quoted, sizeof(quoted), "\"%s\"", key);
	for (const char *p = text; (p = strstr(p, quoted)); p += len) {
		const char *v = p + len;
		v += strspn(v, " \t\r\n");
		if (*v == ':') {
			v++;
			return v + strspn(v, " \t\r\n");
		}
	}
	return NULL;
}

/* A text of plain letters, digits and . _ + - (all this file has); "" when it isn't one */
static void
word_of(const char *text, const char *key, char *word, size_t size)
{
	static const char plain[] = "abcdefghijklmnopqrstuvwxyz"
		"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._+-";
	const char *v = value_of(text, key);
	word[0] = '\0';
	if (!v || *v != '"') {
		return;
	}
	size_t len = strspn(++v, plain);
	if (v[len] == '"' && len < size) {
		memcpy(word, v, len);
		word[len] = '\0';
	}
}

static enum gesture_action
action_of(const char *text, const char *key, enum gesture_action fallback, bool corner)
{
	char word[32];
	word_of(text, key, word, sizeof(word));
	for (int i = 0; i < GESTURE_ACTION_COUNT; i++) {
		bool corners_only = i == GESTURE_SCREEN_OFF || i == GESTURE_START_APP;
		bool fingers_only = i == GESTURE_APP || i == GESTURE_DESKTOPS
			|| i == GESTURE_WINDOWS;
		if (!strcmp(word, actions[i].name) && !(corner ? fingers_only : corners_only)) {
			return i;
		}
	}
	return fallback;
}

void
gestures_reload(void)
{
	static const char * const direction[] = { "Up", "Down", "Left", "Right" };
	static const char * const corner[] = {
		"TopLeft", "TopRight", "BottomLeft", "BottomRight" };

	char path[4096], key[48];
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(path, sizeof(path), "%s/nimbus/gestures.json", xdg);
	} else {
		snprintf(path, sizeof(path), "%s/.config/nimbus/gestures.json", home ? home : "");
	}
	FILE *f = fopen(path, "r");
	if (!f) {
		loaded = false;
		return;
	}
	static char text[16384];
	size_t len = fread(text, 1, sizeof(text) - 1, f);
	fclose(f);
	text[len] = '\0';
	while (len && strchr(" \t\r\n", text[len - 1])) {
		text[--len] = '\0';
	}
	if (!len || text[len - 1] != '}') {
		wlr_log(WLR_ERROR, "firebox: gestures.json couldn't be read; gestures stay as they were");
		return;
	}

	struct gesture_settings s = defaults;
	for (int fingers = 0; fingers < 2; fingers++) {
		for (int d = 0; d < GESTURE_DIRECTIONS; d++) {
			snprintf(key, sizeof(key), "swipe%d%s", fingers + 3, direction[d]);
			s.swipe[fingers][d] = action_of(text, key, s.swipe[fingers][d], false);
		}
	}
	s.pinch_in = action_of(text, "pinchIn", s.pinch_in, false);
	s.pinch_out = action_of(text, "pinchOut", s.pinch_out, false);
	const char *touch = value_of(text, "touchscreen");
	s.touchscreen = !touch || strncmp(touch, "false", 5);
	for (int c = 0; c < CORNER_COUNT; c++) {
		snprintf(key, sizeof(key), "corner%s", corner[c]);
		s.corner[c] = action_of(text, key, GESTURE_NONE, true);
		snprintf(key, sizeof(key), "corner%sApp", corner[c]);
		word_of(text, key, s.corner_app[c], sizeof(s.corner_app[c]));
		if (s.corner[c] == GESTURE_START_APP && !s.corner_app[c][0]) {
			s.corner[c] = GESTURE_NONE;
		}
	}
	const char *wait = value_of(text, "cornerDelay");
	int ms = wait ? atoi(wait) : 0;
	if (ms >= 100 && ms <= 2000) {
		s.corner_ms = ms;
	}
	set = s;
	loaded = true;
}

/* ------------------------------------------------------------- the actions */

static void
screens_off(void)
{
	dark.count = 0;
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (output->wlr_output->enabled && dark.count < (int)ARRAY_SIZE(dark.name)) {
			snprintf(dark.name[dark.count++], sizeof(dark.name[0]), "%s",
				output->wlr_output->name);
		}
	}
	dark.waiting = dark.count > 0;
	dark.since = gesture_now_ms();
}

static void
screens_on(void *data)
{
	dark.lighting = false;
	bool lit = false;
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (output->wlr_output->enabled) {
			continue;
		}
		for (int i = 0; i < dark.count; i++) {
			if (!strcmp(dark.name[i], output->wlr_output->name)) {
				wlr_output_state_set_enabled(&output->pending, true);
				output_state_commit(output);
				lit = true;
				break;
			}
		}
	}
	/* Turning them off can take a moment: keep waiting for it, but not for ever */
	if (lit || gesture_now_ms() - dark.since > 15000) {
		dark.waiting = false;
	}
	if (lit) {
		cursor_update_image(&server.seat);
	}
}

void
gesture_activity(void)
{
	/* the first moment is the hand leaving the touchpad */
	if (!dark.waiting || dark.lighting || gesture_now_ms() - dark.since < 700) {
		return;
	}
	/* not in the middle of the event that woke them */
	dark.lighting = true;
	wl_event_loop_add_idle(server.wl_event_loop, screens_on, NULL);
}

void
gesture_run(enum gesture_action action, const char *app)
{
	if (action <= GESTURE_NONE || action >= GESTURE_ACTION_COUNT) {
		return;
	}
	wlr_log(WLR_INFO, "firebox: gesture or corner: %s", actions[action].name);
	if (action == GESTURE_START_APP) {
		if (app && *app) {
			/* only plain letters get here (word_of), so nothing to quote */
			char *command = g_strdup_printf("gtk-launch %s", app);
			spawn_async_no_shell(command);
			g_free(command);
		}
		return;
	}
	if (action == GESTURE_SCREEN_OFF) {
		screens_off();
	}
	if (actions[action].command) {
		spawn_async_no_shell(actions[action].command);
	}
}
