// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox (Hearth's compositor, based on labwc): any window as a small video on top. See floating-video.h.
 */
#include "floating-video.h"
#include <assert.h>
#include <math.h>
#include <strings.h>
#include <wlr/types/wlr_output_layout.h>
#include "common/border.h"
#include "common/macros.h"
#include "common/mem.h"
#include "labwc.h"
#include "motion.h"
#include "output.h"
#include "regions.h"
#include "ssd.h"
#include "view.h"

/* From the screen's edges and the bar, and how much of the screen it takes */
#define GAP 16
#define WIDTH_PART 0.26
#define HEIGHT_PART 0.40
#define MIN_WIDTH 320
#define MAX_WIDTH 640

/* What Firefox and Chromium call theirs */
static const char *const browser_titles[] = {
	"Picture-in-Picture",
	"Picture in picture",
};

/* Its place in its corner, at this size; the frame around it is inside the screen too */
static struct wlr_box
corner_box(struct view *view, enum lab_edge corner, int width, int height)
{
	struct wlr_box area = output_usable_area_in_layout_coords(view->output);
	struct border frame = ssd_thickness(view);
	struct wlr_box box = { .width = width, .height = height };
	box.x = corner & LAB_EDGE_LEFT ? area.x + GAP + frame.left
		: area.x + area.width - GAP - frame.right - width;
	box.y = corner & LAB_EDGE_TOP ? area.y + GAP + frame.top
		: area.y + area.height - GAP - frame.bottom - height;
	/* Bigger than the screen: its top left, where its title bar is, stays in reach */
	box.x = MAX(box.x, area.x + frame.left);
	box.y = MAX(box.y, area.y + frame.top);
	return box;
}

static void
place(struct view *view, int width, int height)
{
	if (width <= 0 || height <= 0 || !output_is_usable(view->output)) {
		return;
	}
	view->video.placed = corner_box(view, view->video.corner, width, height);
	view_move_resize(view, view->video.placed);
}

/* Small, in the shape it has now */
static void
small_size(struct view *view, int *width, int *height)
{
	struct wlr_box area = output_usable_area_in_layout_coords(view->output);
	double w = MIN(MAX(area.width * WIDTH_PART, MIN_WIDTH), MAX_WIDTH);
	double shape = 9.0 / 16.0;
	if (view->current.width > 0 && view->current.height > 0) {
		shape = (double)view->current.height / view->current.width;
	}
	double h = w * shape;
	if (h > area.height * HEIGHT_PART) {
		h = area.height * HEIGHT_PART;
		w = h / shape;
	}
	*width = lround(w);
	*height = lround(h);
	view_adjust_size(view, width, height);
}

static void
put_on_top(struct view *view, bool all_desktops)
{
	view_set_layer(view, VIEW_LAYER_ALWAYS_ON_TOP);
	if (view->visible_on_all_workspaces != all_desktops) {
		view_toggle_visible_on_all_workspaces(view);
	}
}

static void
become_normal(struct view *view)
{
	view->video.on = false;
	view_set_layer(view, view->video.layer);
	if (view->visible_on_all_workspaces != view->video.omnipresent) {
		view_toggle_visible_on_all_workspaces(view);
	}
}

static void
start(struct view *view)
{
	if (!view->mapped || view->minimized || !output_is_usable(view->output)) {
		return;
	}
	interactive_cancel(view);
	view_set_shade(view, false);

	view->video.fullscreen = view->fullscreen;
	if (view->fullscreen) {
		view_set_fullscreen(view, false);
	}
	view->video.maximized = view->maximized;
	view->video.tiled = view->tiled;
	zfree(view->video.region);
	if (view->tiled_region) {
		view->video.region = xstrdup(view->tiled_region->name);
	}
	view->video.layer = view->layer;
	view->video.omnipresent = view->visible_on_all_workspaces;
	view->video.geometry = view_is_floating(view) ? view->pending : view->natural_geometry;
	if (wlr_box_empty(&view->video.geometry)) {
		view->video.geometry = view->current;
	}

	int width, height;
	small_size(view, &width, &height);
	motion_view_glide(view);
	view_set_maximized(view, VIEW_AXIS_NONE);
	view_set_untiled(view);

	view->video.on = true;
	view->video.corner = LAB_EDGES_BOTTOM_RIGHT;
	put_on_top(view, true);
	place(view, width, height);
}

static void
stop(struct view *view)
{
	struct wlr_box geo = view->video.geometry;
	interactive_cancel(view);
	motion_view_glide(view);
	become_normal(view);
	if (wlr_box_empty(&geo)) {
		return;   /* a browser's own: only no longer on top */
	}

	/* The screen it was on may be gone */
	struct wlr_box area = output_usable_area_in_layout_coords(view->output);
	struct wlr_box seen;
	struct output *output = output_nearest_to(geo.x + geo.width / 2, geo.y + geo.height / 2);
	if (output_is_usable(output)) {
		area = output_usable_area_in_layout_coords(output);
	}
	if (!wlr_box_intersection(&seen, &geo, &area)) {
		geo.x = area.x + (area.width - geo.width) / 2;
		geo.y = area.y + (area.height - geo.height) / 2;
	}

	struct region *region = view->video.region && view->output
		? regions_from_name(view->video.region, view->output) : NULL;
	if (view->video.maximized != VIEW_AXIS_NONE) {
		view_maximize(view, view->video.maximized);
		view->natural_geometry = geo;
	} else if (region) {
		view_snap_to_region(view, region);
		view->natural_geometry = geo;
	} else if (view->video.tiled != LAB_EDGE_NONE) {
		view_snap_to_edge(view, view->video.tiled,
			/*across_outputs*/ false, /*combine*/ false);
		view->natural_geometry = geo;
	} else {
		view_move_resize(view, geo);
	}
	if (view->video.fullscreen) {
		view_set_fullscreen(view, true);
	}
}

void
floating_video_toggle(struct view *view)
{
	assert(view);
	if (view->video.on) {
		stop(view);
	} else {
		start(view);
	}
}

void
floating_video_check(struct view *view)
{
	if (view->video.on || !view->mapped || !view->title || view->fullscreen) {
		return;
	}
	bool browser = false;
	for (size_t i = 0; i < ARRAY_SIZE(browser_titles); i++) {
		browser |= !strcasecmp(view->title, browser_titles[i]);
	}
	if (!browser) {
		return;
	}
	view->video.on = true;
	view->video.geometry = (struct wlr_box){0};
	view->video.placed = (struct wlr_box){0};
	view->video.maximized = VIEW_AXIS_NONE;
	view->video.tiled = LAB_EDGE_NONE;
	view->video.fullscreen = false;
	view->video.layer = view->layer;
	view->video.omnipresent = view->visible_on_all_workspaces;
	view->video.corner = LAB_EDGES_BOTTOM_RIGHT;
	put_on_top(view, true);
	place(view, view->pending.width, view->pending.height);
}

void
floating_video_dropped(struct view *view)
{
	if (!view->video.on || !output_is_usable(view->output)) {
		return;
	}
	struct wlr_box area = output_usable_area_in_layout_coords(view->output);
	int cx = view->current.x + view->current.width / 2;
	int cy = view->current.y + view->current.height / 2;
	view->video.corner = (cx < area.x + area.width / 2 ? LAB_EDGE_LEFT : LAB_EDGE_RIGHT)
		| (cy < area.y + area.height / 2 ? LAB_EDGE_TOP : LAB_EDGE_BOTTOM);
	motion_view_glide(view);
	place(view, view->pending.width, view->pending.height);
}

void
floating_video_moved(struct view *view)
{
	if (!view->video.on || server.grabbed_view == view || view->pending_configure_serial
			|| view->fullscreen || !view_is_floating(view)
			/* An X11 app that hasn't drawn the size it was given yet */
			|| (view->type != LAB_XDG_SHELL_VIEW
				&& (view->pending.width != view->current.width
					|| view->pending.height != view->current.height))
			|| wlr_box_empty(&view->current)
			|| (view->current.width == view->video.placed.width
				&& view->current.height == view->video.placed.height)) {
		return;
	}
	/* The app took another size than it was given, or the person resized it. `placed` is set first: no loop. */
	place(view, view->current.width, view->current.height);
}

bool
floating_video_forget(struct view *view)
{
	if (!view->video.on) {
		return false;
	}
	struct wlr_box geo = view->video.geometry;
	become_normal(view);
	view->natural_geometry = wlr_box_empty(&geo) ? view->current : geo;
	return true;
}

void
floating_video_destroy(struct view *view)
{
	view->video.on = false;
	zfree(view->video.region);
}
