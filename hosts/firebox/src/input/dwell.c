// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's dwell click (Settings > Accessibility > Click by resting the
 * pointer): rest the pointer, a ring fills at it, then it clicks. Moving away,
 * Esc or a real button stops it, and after a click nothing more happens until
 * the pointer moves away and rests again, so it never keeps clicking. A click
 * is always a press and its release together: no button is ever left down.
 *
 * The settings are Hearth's accessibility.json (hearth-access writes it). Off
 * by default; while it's off there is no timer and nothing is drawn, and while
 * it's on the timer only runs from a movement until the click.
 */
#define _POSIX_C_SOURCE 200809L
#include "input/dwell.h"
#include <cairo.h>
#include <linux/input-event-codes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_pointer_constraints_v1.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include <scenefx/types/wlr_scene.h>
#include "buffer.h"
#include "common/scene-helpers.h"
#include "idle.h"
#include "input/cursor.h"
#include "input/keyboard.h"
#include "labwc.h"

#define SETTLE_MS 150   /* still this long before the ring shows: none while only slowing down */
#define FRAME_MS 33
#define SIZE 64
#define PI 3.14159265358979323846

enum dwell_kind {
	DWELL_LEFT = 0,
	DWELL_DOUBLE,
	DWELL_RIGHT,
	DWELL_MIDDLE,
};

struct dwell_settings {
	bool on;
	int delay, tolerance;
	enum dwell_kind kind;
	unsigned int color;      /* 0xRRGGBB */
};

static struct dwell_settings set;
static struct wl_event_source *timer;
static struct wlr_scene_buffer *ring;

/* where the pointer rests, since when, and whether a click may still happen there */
static bool placed, armed;
static double rest_x, rest_y;
static uint32_t since;
static bool button_down;

/* the Esc that stopped a ring: its release stops here too */
static bool esc_down;
static uint32_t esc_keycode;

static uint32_t
now_ms(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return (uint32_t)(t.tv_sec * 1000 + t.tv_nsec / 1000000);
}

/* ---------------------------------------------------------------- settings */

/* The text after "KEY": in Hearth's flat settings file, or NULL */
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

static int
number_of(const char *text, const char *key, int fallback, int low, int high)
{
	const char *v = value_of(text, key);
	char *end = NULL;
	double n = v ? strtod(v, &end) : 0;
	if (!v || end == v || !isfinite(n)) {
		return fallback;
	}
	return n < low ? low : n > high ? high : (int)lround(n);
}

static void
config_path(char *path, size_t size, const char *file)
{
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(path, size, "%s/%s", xdg, file);
	} else {
		snprintf(path, size, "%s/.config/%s", home ? home : "", file);
	}
}

/* The ring's colour: Mantel's own highlight (FireboxLink.qml writes it), else the Hearth look's */
static unsigned int
read_color(void)
{
	unsigned int color = 0xffd166;
	char path[4096], line[256];
	config_path(path, sizeof(path), "hearth/firebox.conf");
	FILE *f = fopen(path, "r");
	if (!f) {
		return color;
	}
	while (fgets(line, sizeof(line), f)) {
		unsigned int c;
		if (sscanf(line, " ring = #%6x", &c) == 1) {
			color = c;
		}
	}
	fclose(f);
	return color;
}

/* False: the file is there but damaged, so what was read before stays */
static bool
read_settings(struct dwell_settings *s)
{
	*s = (struct dwell_settings){ .delay = 1000, .tolerance = 10 };
	char path[4096];
	config_path(path, sizeof(path), "nimbus/accessibility.json");
	FILE *f = fopen(path, "r");
	if (!f) {
		return true;
	}
	static char text[65536];
	size_t len = fread(text, 1, sizeof(text) - 1, f);
	fclose(f);
	text[len] = '\0';
	while (len && strchr(" \t\r\n", text[len - 1])) {
		text[--len] = '\0';
	}
	if (!len || text[len - 1] != '}') {
		return false;
	}
	const char *v = value_of(text, "dwellClick");
	s->on = v && !strncmp(v, "true", 4);
	s->delay = number_of(text, "dwellDelay", 1000, 300, 3000);
	s->tolerance = number_of(text, "dwellTolerance", 10, 3, 40);
	v = value_of(text, "dwellClickType");
	if (v && !strncmp(v, "\"double\"", 8)) {
		s->kind = DWELL_DOUBLE;
	} else if (v && !strncmp(v, "\"right\"", 7)) {
		s->kind = DWELL_RIGHT;
	} else if (v && !strncmp(v, "\"middle\"", 8)) {
		s->kind = DWELL_MIDDLE;
	}
	if (s->on) {
		s->color = read_color();
	}
	return true;
}

/* ---------------------------------------------------------------- the ring */

/* Clicks go through it, to what's under the pointer */
static bool
never_accepts_input(struct wlr_scene_buffer *buffer, double *sx, double *sy)
{
	return false;
}

static void
hide_ring(void)
{
	if (ring) {
		wlr_scene_node_destroy(&ring->node);
		ring = NULL;
	}
}

static void
arc(cairo_t *cairo, double width, double r, double g, double b, double a, double part)
{
	cairo_set_line_width(cairo, width);
	cairo_set_source_rgba(cairo, r, g, b, a);
	cairo_new_path(cairo);
	cairo_arc(cairo, SIZE / 2.0, SIZE / 2.0, SIZE / 2.0 - 6,
		-PI / 2, -PI / 2 + 2 * PI * part);
	cairo_stroke(cairo);
}

/* Which click it will be (nothing for a plain left click) */
static void
draw_name(cairo_t *cairo, const char *name)
{
	cairo_text_extents_t e;
	cairo_select_font_face(cairo, "sans-serif", CAIRO_FONT_SLANT_NORMAL,
		CAIRO_FONT_WEIGHT_BOLD);
	cairo_set_font_size(cairo, 10);
	cairo_text_extents(cairo, name, &e);
	double w = e.x_advance + 10, h = 16, x = (SIZE - w) / 2, y = SIZE - h;
	cairo_new_path(cairo);
	cairo_arc(cairo, x + h / 2, y + h / 2, h / 2, PI / 2, 3 * PI / 2);
	cairo_arc(cairo, x + w - h / 2, y + h / 2, h / 2, -PI / 2, PI / 2);
	cairo_close_path(cairo);
	cairo_set_source_rgba(cairo, 0, 0, 0, 0.78);
	cairo_fill(cairo);
	cairo_set_source_rgba(cairo, 1, 1, 1, 1);
	cairo_move_to(cairo, x + 5, y + 11.5);
	cairo_show_text(cairo, name);
}

static void
show_ring(double part)
{
	static const char * const names[] = { NULL, "Double", "Right", "Middle" };
	struct wlr_output *output = wlr_output_layout_output_at(
		server.output_layout, rest_x, rest_y);
	struct lab_data_buffer *buffer =
		buffer_create_cairo(SIZE, SIZE, output ? output->scale : 1);
	if (!buffer) {
		return;
	}
	cairo_t *cairo = cairo_create(buffer->surface);
	cairo_set_line_cap(cairo, CAIRO_LINE_CAP_ROUND);
	arc(cairo, 6, 0, 0, 0, 0.45, 1);
	arc(cairo, 4, 1, 1, 1, 0.35, 1);
	arc(cairo, 4, (set.color >> 16 & 0xff) / 255.0, (set.color >> 8 & 0xff) / 255.0,
		(set.color & 0xff) / 255.0, 1, fmax(0.02, part));
	if (names[set.kind]) {
		draw_name(cairo, names[set.kind]);
	}
	cairo_destroy(cairo);
	cairo_surface_flush(buffer->surface);

	if (!ring) {
		ring = lab_wlr_scene_buffer_create(&server.scene->tree, NULL);
		ring->point_accepts_input = never_accepts_input;
		wlr_scene_node_set_position(&ring->node,
			(int)lround(rest_x) - SIZE / 2, (int)lround(rest_y) - SIZE / 2);
		wlr_scene_buffer_set_dest_size(ring, SIZE, SIZE);
	}
	wlr_scene_node_raise_to_top(&ring->node);
	wlr_scene_buffer_set_buffer(ring, &buffer->base);
	wlr_buffer_drop(&buffer->base);
}

/* ----------------------------------------------------------- the countdown */

/* No click at this resting place: the next one needs the pointer to move away */
static void
stop(void)
{
	armed = false;
	hide_ring();
	if (timer) {
		wl_event_source_timer_update(timer, 0);
	}
}

static void
rest_here(bool arm)
{
	rest_x = server.seat.cursor->x;
	rest_y = server.seat.cursor->y;
	since = now_ms();
	placed = true;
	armed = arm;
}

static bool
moved_away(void)
{
	return hypot(server.seat.cursor->x - rest_x, server.seat.cursor->y - rest_y)
		> set.tolerance;
}

/* A window being moved, something dragged, or a game that took the pointer */
static bool
pointer_is_busy(void)
{
	struct seat *seat = &server.seat;
	return button_down || seat->drag.active || !seat->cursor_visible
		|| server.input_mode == LAB_INPUT_STATE_MOVE
		|| server.input_mode == LAB_INPUT_STATE_RESIZE
		|| (seat->current_constraint && seat->current_constraint->type
			== WLR_POINTER_CONSTRAINT_V1_LOCKED);
}

static void
click(void)
{
	struct seat *seat = &server.seat;
	uint32_t button = set.kind == DWELL_RIGHT ? BTN_RIGHT
		: set.kind == DWELL_MIDDLE ? BTN_MIDDLE : BTN_LEFT;
	int times = set.kind == DWELL_DOUBLE ? 2 : 1;
	idle_manager_notify_activity(seat->wlr_seat);
	for (int i = 0; i < times; i++) {
		cursor_emulate_button(seat, button,
			WL_POINTER_BUTTON_STATE_PRESSED, now_ms());
		cursor_emulate_button(seat, button,
			WL_POINTER_BUTTON_STATE_RELEASED, now_ms());
	}
}

static int
tick(void *data)
{
	if (!set.on || !armed) {
		return 0;
	}
	if (pointer_is_busy() || moved_away()) {
		stop();
		return 0;
	}
	int waited = (int)(now_ms() - since) - SETTLE_MS;
	if (waited < 0) {
		wl_event_source_timer_update(timer, -waited);
		return 0;
	}
	if (waited >= set.delay) {
		stop();
		click();
		return 0;
	}
	show_ring((double)waited / set.delay);
	wl_event_source_timer_update(timer, FRAME_MS);
	return 0;
}

void
dwell_moved(void)
{
	if (!set.on) {
		return;
	}
	if (button_down) {
		rest_here(false);
		return;
	}
	if (placed && !moved_away()) {
		return;       /* still resting: small wobbles don't start it again */
	}
	/* the first place it hears of is where the pointer already was: no click there */
	bool arm = placed;
	stop();
	rest_here(arm);
	if (arm) {
		wl_event_source_timer_update(timer, SETTLE_MS);
	}
}

void
dwell_button(bool pressed)
{
	button_down = pressed;
	if (set.on) {
		stop();
		rest_here(false);
	}
}

bool
dwell_key(struct keyboard *keyboard, struct wlr_keyboard_key_event *event)
{
	bool pressed = event->state == WL_KEYBOARD_KEY_STATE_PRESSED;
	if (esc_down && event->keycode == esc_keycode) {
		esc_down = pressed;
		return true;
	}
	if (!ring || !pressed || !keyboard->wlr_keyboard->xkb_state) {
		return false;
	}
	uint32_t held = wlr_keyboard_get_modifiers(keyboard->wlr_keyboard)
		& (WLR_MODIFIER_SHIFT | WLR_MODIFIER_CTRL | WLR_MODIFIER_ALT
			| WLR_MODIFIER_LOGO);
	if (held || xkb_state_key_get_one_sym(keyboard->wlr_keyboard->xkb_state,
			event->keycode + 8) != XKB_KEY_Escape) {
		return false;
	}
	stop();
	esc_down = true;
	esc_keycode = event->keycode;
	return true;
}

void
dwell_reload(void)
{
	struct dwell_settings next;
	if (!read_settings(&next)) {
		wlr_log(WLR_ERROR, "firebox: accessibility.json couldn't be read; dwell click stays %s",
			set.on ? "on" : "off");
		return;
	}
	if (next.on == set.on && next.delay == set.delay && next.tolerance == set.tolerance
			&& next.kind == set.kind && next.color == set.color) {
		return;
	}
	bool was_on = set.on;
	if (was_on) {
		stop();
	}
	set = next;
	if (!set.on) {
		if (timer) {
			wl_event_source_remove(timer);
			timer = NULL;
		}
		placed = false;
		if (was_on) {
			wlr_log(WLR_INFO, "firebox: dwell click off");
		}
		return;
	}
	if (!timer) {
		timer = wl_event_loop_add_timer(server.wl_event_loop, tick, NULL);
		if (!timer) {
			set.on = false;
			return;
		}
	}
	/* the pointer is on the switch that was just clicked: nothing happens until it moves away */
	rest_here(false);
	wlr_log(WLR_INFO, "firebox: dwell click after %d ms", set.delay);
}
