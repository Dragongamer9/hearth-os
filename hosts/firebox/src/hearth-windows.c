// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox: where each window is, for Hearth Pilot (Hearth OS docs/PILOT.md, "Boxes over every button").
 *
 * On Wayland an app tells a screen reader where a button is inside its own window, never where that window is on the
 * screen (only the compositor knows). So Firebox writes $XDG_RUNTIME_DIR/firebox-windows.json: every shown window
 * with its app id, title, whether it's in front, and where its content is (x, y, width, height in layout points, the
 * same points the pointer moves in; the title bar Firebox draws is outside it). Hearth Pilot adds a window's place to
 * its buttons' places, so its boxes and clicks land exactly on them.
 *
 * Written a tenth of a second after a change, once however many changes came in between, and never while nothing
 * changes (no timer runs at rest). Written to a temporary file and renamed, so a reader never sees half of it. The
 * folder is the person's own runtime folder (0700); nothing leaves this PC.
 */
#include "hearth-windows.h"
#include <linux/input-event-codes.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/log.h>
#include "labwc.h"
#include "view.h"

static struct wl_event_source *timer;

/* A JSON string: quotes, backslashes and control characters escaped; at most 300 bytes of the text. */
static void
put_string(FILE *f, const char *s)
{
	fputc('"', f);
	size_t n = 0;
	for (const unsigned char *p = (const unsigned char *)(s ? s : ""); *p && n < 300; p++, n++) {
		if (*p == '"' || *p == '\\') {
			fputc('\\', f);
			fputc(*p, f);
		} else if (*p < 0x20) {
			fprintf(f, "\\u%04x", *p);
		} else {
			fputc(*p, f);
		}
	}
	fputc('"', f);
}

static int
write_now(void *data)
{
	(void)data;
	const char *run = getenv("XDG_RUNTIME_DIR");
	if (!run || !*run) {
		return 0;
	}
	char path[4096], tmp[4200];
	if (snprintf(path, sizeof(path), "%s/firebox-windows.json", run) >= (int)sizeof(path)) {
		return 0;
	}
	snprintf(tmp, sizeof(tmp), "%s.%d.tmp", path, (int)getpid());
	FILE *f = fopen(tmp, "w");
	if (!f) {
		wlr_log(WLR_DEBUG, "firebox-windows: %s can't be written", tmp);
		return 0;
	}
	/* the whole screen (every output), so a place on it can be told as a share of it (Hearth Pilot's clicks) */
	struct wlr_box all = {0};
	wlr_output_layout_get_box(server.output_layout, NULL, &all);
	fprintf(f, "{\"version\":1,\"screen\":{\"x\":%d,\"y\":%d,\"width\":%d,\"height\":%d},\"windows\":[",
		all.x, all.y, all.width, all.height);
	bool first = true;
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (!view->mapped || view->minimized) {
			continue;
		}
		fprintf(f, "%s{\"app\":", first ? "" : ",");
		put_string(f, view->app_id);
		fprintf(f, ",\"title\":");
		put_string(f, view->title);
		/* the app's process, so Hearth's own apps (which tell Hearth Pilot what they show by their pid) are matched */
		pid_t pid = view->impl && view->impl->get_pid ? view->impl->get_pid(view) : -1;
		fprintf(f, ",\"front\":%s,\"x\":%d,\"y\":%d,\"width\":%d,\"height\":%d,\"fullscreen\":%s,\"pid\":%d}",
			view == server.active_view ? "true" : "false",
			view->current.x, view->current.y, view->current.width, view->current.height,
			view->fullscreen ? "true" : "false", (int)pid);
		first = false;
	}
	fprintf(f, "]}\n");
	bool ok = fflush(f) == 0;
	ok = (fclose(f) == 0) && ok;
	if (!ok || rename(tmp, path) != 0) {
		unlink(tmp);
	}
	return 0;
}

void
hearth_windows_changed(void)
{
	if (!timer && server.wl_event_loop) {
		timer = wl_event_loop_add_timer(server.wl_event_loop, write_now, NULL);
	}
	if (timer) {
		wl_event_source_timer_update(timer, 100);
	}
}

/* ------------------------------------------------------------------ stopping Hearth Pilot by hand */

static long long
now_ms(clockid_t clock)
{
	struct timespec ts;
	clock_gettime(clock, &ts);
	return (long long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

/* Hearth Pilot is working now: its mark is looked for at most every quarter second, so a mouse that sends a
 * thousand moves a second costs a handful of checks. */
static bool
pilot_working(void)
{
	static long long checked = -1000;
	static bool working;
	long long now = now_ms(CLOCK_MONOTONIC);
	if (now - checked >= 250) {
		checked = now;
		const char *run = getenv("XDG_RUNTIME_DIR");
		char path[512];
		snprintf(path, sizeof(path), "%s/hearth-pilot-working", run && *run ? run : "/tmp");
		working = access(path, F_OK) == 0;
	}
	return working;
}

static void
write_stop(const char *why)
{
	static long long last;
	long long now = now_ms(CLOCK_MONOTONIC);
	if (now - last < 500) {
		return;
	}
	last = now;
	const char *run = getenv("XDG_RUNTIME_DIR");
	char path[512], tmp[540];
	snprintf(path, sizeof(path), "%s/hearth-pilot-stop", run && *run ? run : "/tmp");
	snprintf(tmp, sizeof(tmp), "%s.%d.tmp", path, (int)getpid());
	FILE *f = fopen(tmp, "w");
	if (!f) {
		return;
	}
	fprintf(f, "{\"why\":\"%s\",\"at\":%lld}\n", why, now_ms(CLOCK_REALTIME));
	bool ok = fclose(f) == 0;
	if (!ok || rename(tmp, path) != 0) {
		unlink(tmp);
	}
}

void
hearth_pilot_key(unsigned int keycode, bool pressed, bool is_virtual)
{
	static long long last_esc = -10000;
	if (is_virtual || !pressed || keycode != KEY_ESC || !pilot_working()) {
		return;
	}
	long long now = now_ms(CLOCK_MONOTONIC);
	if (now - last_esc <= 600) {
		write_stop("esc");
		last_esc = -10000;
	} else {
		last_esc = now;
	}
}

void
hearth_pilot_motion(double dx, double dy)
{
	/* a real hand moves more than a nudge: 24 points within a quarter second */
	static long long since;
	static double moved;
	if (!pilot_working()) {
		moved = 0;
		return;
	}
	long long now = now_ms(CLOCK_MONOTONIC);
	if (now - since > 250) {
		since = now;
		moved = 0;
	}
	moved += fabs(dx) + fabs(dy);
	if (moved >= 24) {
		write_stop("mouse");
		moved = 0;
	}
}
