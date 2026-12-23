// SPDX-License-Identifier: GPL-2.0-only
/*
 * A pretend touchpad and touchscreen for firebox-gestures-test.sh. There is no
 * protocol to fake a gesture with (as there is for a mouse), so with
 * FIREBOX_GESTURE_TEST set to a named pipe, each line in it becomes an event of
 * a device that is added the way a real one is:
 *   natural 0|1
 *   swipe begin FINGERS | move DX DY | end | cancel
 *   pinch begin FINGERS | move DX DY SCALE | end | cancel
 *   touch down ID X Y | move ID X Y | up ID          (X and Y from 0 to 1)
 */
#define _POSIX_C_SOURCE 200809L
#include "input/gesture-test.h"
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/backend.h>
#include <wlr/interfaces/wlr_pointer.h>
#include <wlr/interfaces/wlr_touch.h>
#include <wlr/util/log.h>
#include "input/gesture-settings.h"
#include "labwc.h"

static const struct wlr_pointer_impl pointer_impl = { .name = "firebox-test-touchpad" };
static const struct wlr_touch_impl touch_impl = { .name = "firebox-test-touchscreen" };
static struct wlr_pointer pointer;
static struct wlr_touch touch;
static bool made, natural;
static int fd = -1;
static struct wl_event_source *source;

bool
gesture_test_natural(void)
{
	return natural;
}

static void
make_devices(void)
{
	if (made) {
		return;
	}
	made = true;
	wlr_pointer_init(&pointer, &pointer_impl, "Firebox test touchpad");
	wlr_touch_init(&touch, &touch_impl, "Firebox test touchscreen");
	wl_signal_emit_mutable(&server.backend->events.new_input, &pointer.base);
	wl_signal_emit_mutable(&server.backend->events.new_input, &touch.base);
}

static void
swipe_line(const char *what, const char *rest)
{
	uint32_t now = gesture_now_ms();
	if (!strcmp(what, "begin")) {
		struct wlr_pointer_swipe_begin_event e = {
			.pointer = &pointer, .time_msec = now, .fingers = atoi(rest) };
		wl_signal_emit_mutable(&pointer.events.swipe_begin, &e);
	} else if (!strcmp(what, "move")) {
		struct wlr_pointer_swipe_update_event e = {
			.pointer = &pointer, .time_msec = now, .fingers = 3 };
		sscanf(rest, "%lf %lf", &e.dx, &e.dy);
		wl_signal_emit_mutable(&pointer.events.swipe_update, &e);
	} else {
		struct wlr_pointer_swipe_end_event e = {
			.pointer = &pointer, .time_msec = now,
			.cancelled = !strcmp(what, "cancel") };
		wl_signal_emit_mutable(&pointer.events.swipe_end, &e);
	}
}

static void
pinch_line(const char *what, const char *rest)
{
	uint32_t now = gesture_now_ms();
	if (!strcmp(what, "begin")) {
		struct wlr_pointer_pinch_begin_event e = {
			.pointer = &pointer, .time_msec = now, .fingers = atoi(rest) };
		wl_signal_emit_mutable(&pointer.events.pinch_begin, &e);
	} else if (!strcmp(what, "move")) {
		struct wlr_pointer_pinch_update_event e = {
			.pointer = &pointer, .time_msec = now, .fingers = 2, .scale = 1 };
		sscanf(rest, "%lf %lf %lf", &e.dx, &e.dy, &e.scale);
		wl_signal_emit_mutable(&pointer.events.pinch_update, &e);
	} else {
		struct wlr_pointer_pinch_end_event e = {
			.pointer = &pointer, .time_msec = now,
			.cancelled = !strcmp(what, "cancel") };
		wl_signal_emit_mutable(&pointer.events.pinch_end, &e);
	}
}

static void
touch_line(const char *what, const char *rest)
{
	uint32_t now = gesture_now_ms();
	int id = 0;
	double x = 0, y = 0;
	sscanf(rest, "%d %lf %lf", &id, &x, &y);
	if (!strcmp(what, "down")) {
		struct wlr_touch_down_event e = {
			.touch = &touch, .time_msec = now, .touch_id = id, .x = x, .y = y };
		wl_signal_emit_mutable(&touch.events.down, &e);
	} else if (!strcmp(what, "move")) {
		struct wlr_touch_motion_event e = {
			.touch = &touch, .time_msec = now, .touch_id = id, .x = x, .y = y };
		wl_signal_emit_mutable(&touch.events.motion, &e);
	} else {
		struct wlr_touch_up_event e = {
			.touch = &touch, .time_msec = now, .touch_id = id };
		wl_signal_emit_mutable(&touch.events.up, &e);
	}
	wl_signal_emit_mutable(&touch.events.frame, NULL);
}

static void
do_line(char *line)
{
	char device[16], what[16];
	int rest = 0;
	if (sscanf(line, "%15s %15s %n", device, what, &rest) < 2) {
		return;
	}
	make_devices();
	if (!strcmp(device, "natural")) {
		natural = atoi(what);
	} else if (!strcmp(device, "swipe")) {
		swipe_line(what, line + rest);
	} else if (!strcmp(device, "pinch")) {
		pinch_line(what, line + rest);
	} else if (!strcmp(device, "touch")) {
		touch_line(what, line + rest);
	}
}

static int
readable(int pipe, uint32_t mask, void *data)
{
	static char text[4096];
	static size_t len;
	ssize_t got;
	while ((got = read(pipe, text + len, sizeof(text) - 1 - len)) > 0) {
		len += got;
		text[len] = '\0';
		char *line = text, *end;
		while ((end = strchr(line, '\n'))) {
			*end = '\0';
			do_line(line);
			line = end + 1;
		}
		len -= line - text;
		memmove(text, line, len + 1);
		if (len == sizeof(text) - 1) {
			len = 0;
		}
	}
	return 0;
}

void
gesture_test_init(void)
{
	const char *path = getenv("FIREBOX_GESTURE_TEST");
	if (!path || !*path) {
		return;
	}
	/* for reading and writing, so it stays open between the test's writers */
	fd = open(path, O_RDWR | O_NONBLOCK | O_CLOEXEC);
	if (fd < 0) {
		wlr_log_errno(WLR_ERROR, "firebox: no test pipe at %s", path);
		return;
	}
	source = wl_event_loop_add_fd(server.wl_event_loop, fd, WL_EVENT_READABLE,
		readable, NULL);
}

void
gesture_test_finish(void)
{
	if (source) {
		wl_event_source_remove(source);
		source = NULL;
	}
	if (fd >= 0) {
		close(fd);
		fd = -1;
	}
}
