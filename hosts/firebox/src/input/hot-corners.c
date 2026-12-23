// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's hot corners (Settings > Personalization > Windows & desktops): the
 * pointer resting a moment in a corner of the screen does something, once,
 * until it leaves the corner again. All off by default; there's no timer while
 * they're off, and otherwise it runs only from reaching a corner until the
 * moment is over.
 *
 * With screens side by side, a corner where the pointer can go on to the next
 * screen isn't one: only the corners that stop the pointer count.
 */
#include "input/hot-corners.h"
#include <math.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/types/wlr_pointer_constraints_v1.h>
#include <wlr/types/wlr_seat.h>
#include "input/gesture-settings.h"
#include "labwc.h"
#include "output.h"
#include "session-lock.h"
#include "view.h"

#define LEAVE 12       /* this far from the corner is out of it */

static bool any;
static bool button_down;
static struct wl_event_source *timer;

static enum hot_corner in = CORNER_NONE;
static double corner_x, corner_y;
static struct wlr_output *corner_output;    /* only compared, never read */

static bool
screen_at(int x, int y)
{
	return wlr_output_layout_contains_point(server.output_layout, NULL, x, y);
}

static enum hot_corner
corner_under_pointer(struct wlr_output **output)
{
	double x = server.seat.cursor->x, y = server.seat.cursor->y;
	*output = wlr_output_layout_output_at(server.output_layout, x, y);
	if (!*output) {
		return CORNER_NONE;
	}
	struct wlr_box box;
	wlr_output_layout_get_box(server.output_layout, *output, &box);
	int right_edge = box.x + box.width - 1, bottom_edge = box.y + box.height - 1;
	bool left = x < box.x + 1, right = x >= right_edge;
	bool top = y < box.y + 1, bottom = y >= bottom_edge;
	if (!(left || right) || !(top || bottom)) {
		return CORNER_NONE;
	}
	int cx = left ? box.x : right_edge, cy = top ? box.y : bottom_edge;
	if (screen_at(left ? cx - 1 : cx + 1, cy) || screen_at(cx, top ? cy - 1 : cy + 1)) {
		return CORNER_NONE;
	}
	corner_x = cx;
	corner_y = cy;
	return top ? (left ? CORNER_TOP_LEFT : CORNER_TOP_RIGHT)
		: (left ? CORNER_BOTTOM_LEFT : CORNER_BOTTOM_RIGHT);
}

/* A game or a video over the whole screen: the window in front there */
static bool
is_full_screen(struct wlr_output *wlr_output)
{
	struct view *view;
	for_each_view(view, &server.views, LAB_VIEW_CRITERIA_CURRENT_WORKSPACE) {
		if (view->minimized || !view->output
				|| view->output->wlr_output != wlr_output) {
			continue;
		}
		if (view->fullscreen) {
			return true;
		}
		if (view->layer != VIEW_LAYER_ALWAYS_ON_TOP) {
			return false;
		}
	}
	return false;
}

static bool
is_busy(void)
{
	struct seat *seat = &server.seat;
	return button_down || seat->drag.active || !seat->cursor_visible
		|| seat->wlr_seat->pointer_state.button_count > 0
		|| server.input_mode != LAB_INPUT_STATE_PASSTHROUGH
		|| server.session_lock_manager->locked
		|| (seat->current_constraint && seat->current_constraint->type
			== WLR_POINTER_CONSTRAINT_V1_LOCKED);
}

static void
stop(void)
{
	if (timer) {
		wl_event_source_timer_update(timer, 0);
	}
}

static int
rested(void *data)
{
	struct wlr_output *output;
	if (in == CORNER_NONE || is_busy() || corner_under_pointer(&output) != in
			|| output != corner_output || is_full_screen(output)) {
		return 0;
	}
	const struct gesture_settings *set = gesture_settings();
	gesture_run(set->corner[in], set->corner_app[in]);
	return 0;
}

void
hot_corners_moved(void)
{
	if (!any) {
		return;
	}
	if (in != CORNER_NONE) {
		if (fabs(server.seat.cursor->x - corner_x) <= LEAVE
				&& fabs(server.seat.cursor->y - corner_y) <= LEAVE) {
			return;      /* still there: once is enough */
		}
		in = CORNER_NONE;
		stop();
	}
	struct wlr_output *output;
	enum hot_corner corner = corner_under_pointer(&output);
	if (corner == CORNER_NONE) {
		return;
	}
	in = corner;
	corner_output = output;
	/* dragged there: nothing, also not when the button is let go in the corner */
	if (gesture_settings()->corner[corner] != GESTURE_NONE && !is_busy()) {
		wl_event_source_timer_update(timer, gesture_settings()->corner_ms);
	}
}

void
hot_corners_button(bool pressed)
{
	button_down = pressed;
	if (any && pressed) {
		stop();
	}
}

void
hot_corners_finish(void)
{
	if (timer) {
		wl_event_source_remove(timer);
		timer = NULL;
	}
	any = false;
	in = CORNER_NONE;
}

void
hot_corners_reload(void)
{
	bool on = false;
	for (int i = 0; i < CORNER_COUNT; i++) {
		on |= gesture_settings()->corner[i] != GESTURE_NONE;
	}
	if (!on) {
		hot_corners_finish();
		return;
	}
	stop();
	if (!timer) {
		timer = wl_event_loop_add_timer(server.wl_event_loop, rested, NULL);
	}
	any = timer != NULL;
}
