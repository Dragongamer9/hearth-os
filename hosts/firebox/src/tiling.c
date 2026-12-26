// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's "Tile windows" (GNOME style, Extensions): the windows on a desktop
 * share its screen side by side. One fills it, two are halves, three or more
 * are one big one on the left and the rest in a column (from five on, a grid).
 *
 * Mantel asks for it by keeping $XDG_RUNTIME_DIR/hearth-tile. Windows are only
 * put in place when one comes, goes, is minimized or changes desktop, so one
 * you move or size yourself stays there until then. Dialogs, small videos,
 * full-screen windows and windows on top are left alone. Without the file
 * there is no timer and nothing happens; taking it away leaves every window
 * where it is.
 */
#define _POSIX_C_SOURCE 200809L
#include "tiling.h"
#include <glib.h>
#include <math.h>
#include <stdlib.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_output.h>
#include "common/border.h"
#include "common/macros.h"
#include "config/types.h"
#include "labwc.h"
#include "output.h"
#include "ssd.h"
#include "view.h"
#include "workspaces.h"

#define SETTLE_MS 90
#define MOST 24
#define GAP 8
#define MIN_W 220
#define MIN_H 140

static struct wl_event_source *timer;
/* what was arranged last on each desktop and screen: another set of windows is arranged again */
static struct {
	const void *workspace;
	const void *output;
	uint64_t set;
} seen[32];

static bool
wanted(void)
{
	const char *run = getenv("XDG_RUNTIME_DIR");
	if (!run || !*run) {
		return false;
	}
	gchar *path = g_build_filename(run, "hearth-tile", NULL);
	bool there = access(path, F_OK) == 0;
	g_free(path);
	return there;
}

static bool
tiles(struct view *view)
{
	return view->mapped && !view->minimized && !view->fullscreen
		&& view->layer == VIEW_LAYER_NORMAL && view->output
		&& output_is_usable(view->output)
		&& !view_is_modal_dialog(view);
}

static bool
is_new(struct output *output, uint64_t set)
{
	const void *ws = server.workspaces.current;
	size_t at = ((uintptr_t)ws / 64 + (uintptr_t)output / 64) % ARRAY_SIZE(seen);
	for (size_t i = 0; i < ARRAY_SIZE(seen); i++) {
		if (seen[i].workspace == ws && seen[i].output == output) {
			at = i;
			break;
		}
		if (!seen[i].workspace) {
			at = i;
			break;
		}
	}
	bool same = seen[at].workspace == ws && seen[at].output == output && seen[at].set == set;
	seen[at].workspace = ws;
	seen[at].output = output;
	seen[at].set = set;
	return !same;
}

static int
by_age(const void *a, const void *b)
{
	const struct view *x = *(struct view *const *)a;
	const struct view *y = *(struct view *const *)b;
	return x->creation_id < y->creation_id ? -1 : x->creation_id > y->creation_id;
}

/* The I-th of N windows' place (frame and all) in AREA */
static struct wlr_box
place(int i, int n, struct wlr_box area)
{
	int col = 0, cols = 1, row = 0, rows = 1;
	if (n >= 5) {
		cols = (int)ceil(sqrt(n));
		rows = (n + cols - 1) / cols;
		row = i / cols;
		col = i % cols;
		if (row == rows - 1) {
			/* the last row's windows share all of its width */
			cols = n - row * cols;
		}
	} else if (n > 1) {
		cols = 2;
		col = i > 0;
		rows = i > 0 ? n - 1 : 1;
		row = i > 0 ? i - 1 : 0;
	}
	int x0 = area.x + area.width * col / cols, x1 = area.x + area.width * (col + 1) / cols;
	int y0 = area.y + area.height * row / rows, y1 = area.y + area.height * (row + 1) / rows;
	return (struct wlr_box){ .x = x0, .y = y0, .width = x1 - x0, .height = y1 - y0 };
}

static void
arrange(struct output *output, struct view **views, int n)
{
	struct wlr_box area = output_usable_area_in_layout_coords(output);
	/* a gap round every window: half here, half round each place */
	area.x += GAP / 2;
	area.y += GAP / 2;
	area.width -= GAP;
	area.height -= GAP;
	for (int i = 0; i < n; i++) {
		struct wlr_box box = place(i, n, area);
		struct border b = ssd_thickness(views[i]);
		box.x += GAP / 2 + b.left;
		box.y += GAP / 2 + b.top;
		box.width -= GAP + b.left + b.right;
		box.height -= GAP + b.top + b.bottom;
		if (box.width < MIN_W || box.height < MIN_H) {
			return; /* too many for this screen: they stay where they are */
		}
		if (views[i]->maximized != VIEW_AXIS_NONE) {
			view_set_maximized(views[i], VIEW_AXIS_NONE);
		}
		view_set_untiled(views[i]);
		view_move_resize(views[i], box);
	}
}

static int
settled(void *data)
{
	if (!wanted()) {
		/* turned off: windows stay; turned on again, everything is arranged */
		for (size_t i = 0; i < ARRAY_SIZE(seen); i++) {
			seen[i].workspace = NULL;
		}
		return 0;
	}
	if (server.input_mode != LAB_INPUT_STATE_PASSTHROUGH) {
		/* a window is being moved or a menu is open: after it */
		wl_event_source_timer_update(timer, 4 * SETTLE_MS);
		return 0;
	}
	struct wl_array all;
	wl_array_init(&all);
	view_array_append(&all, LAB_VIEW_CRITERIA_CURRENT_WORKSPACE | LAB_VIEW_CRITERIA_NO_DIALOG);
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (!output_is_usable(output)) {
			continue;
		}
		struct view *mine[MOST];
		int n = 0;
		struct view **it;
		wl_array_for_each(it, &all) {
			if (n < MOST && (*it)->output == output && tiles(*it)) {
				mine[n++] = *it;
			}
		}
		qsort(mine, n, sizeof(mine[0]), by_age);
		uint64_t set = 1469598103934665603ULL;
		for (int i = 0; i < n; i++) {
			set = (set ^ mine[i]->creation_id) * 1099511628211ULL;
		}
		if (n > 0 && is_new(output, set)) {
			arrange(output, mine, n);
		}
	}
	wl_array_release(&all);
	return 0;
}

void
tiling_check(void)
{
	if (!timer) {
		if (!wanted()) {
			return;
		}
		timer = wl_event_loop_add_timer(server.wl_event_loop, settled, NULL);
		if (!timer) {
			return;
		}
	}
	wl_event_source_timer_update(timer, SETTLE_MS);
}

void
tiling_finish(void)
{
	if (timer) {
		wl_event_source_remove(timer);
		timer = NULL;
	}
}
