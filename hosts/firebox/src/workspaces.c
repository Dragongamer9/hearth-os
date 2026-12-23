// SPDX-License-Identifier: GPL-2.0-only
#define _POSIX_C_SOURCE 200809L
#include "workspaces.h"
#include <assert.h>
#include <cairo.h>
#include <pango/pangocairo.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/types/wlr_ext_workspace_v1.h>
#include <wlr/types/wlr_output_layout.h>
#include <scenefx/types/wlr_scene.h>
#include "buffer.h"
#include "common/font.h"
#include "common/graphic-helpers.h"
#include "common/list.h"
#include "common/mem.h"
#include "common/scene-helpers.h"
#include "config/rcxml.h"
#include "input/keyboard.h"
#include "labwc.h"
#include "output.h"
#include "show-desktop.h"
#include "theme.h"
#include "view.h"

#define EXT_WORKSPACES_VERSION 1

/* The desktop a screen showed before it went away */
struct away_screen {
	struct wl_list link; /* struct server.workspaces.away */
	char *output_name;
	int desktop;
};

/* Internal helpers */
static size_t
parse_workspace_index(const char *name)
{
	/*
	 * We only want to get positive numbers which span the whole string.
	 *
	 * More detailed requirement:
	 *  .---------------.--------------.
	 *  |     Input     | Return value |
	 *  |---------------+--------------|
	 *  | "2nd desktop" |      0       |
	 *  |    "-50"      |      0       |
	 *  |     "0"       |      0       |
	 *  |    "124"      |     124      |
	 *  |    "1.24"     |      0       |
	 *  `------------------------------´
	 *
	 * As atoi() happily parses any numbers until it hits a non-number we
	 * can't really use it for this case. Instead, we use strtol() combined
	 * with further checks for the endptr (remaining non-number characters)
	 * and returned negative numbers.
	 */
	long index;
	char *endptr;
	errno = 0;
	index = strtol(name, &endptr, 10);
	if (errno || *endptr != '\0' || index < 0) {
		return 0;
	}
	return index;
}

static void
_osd_update(void)
{
	struct theme *theme = rc.theme;

	/* Settings */
	uint16_t margin = 10;
	uint16_t padding = 2;
	uint16_t rect_height = theme->osd_workspace_switcher_boxes_height;
	uint16_t rect_width = theme->osd_workspace_switcher_boxes_width;
	bool hide_boxes = theme->osd_workspace_switcher_boxes_width == 0 ||
		theme->osd_workspace_switcher_boxes_height == 0;

	/* Dimensions */
	struct workspace *current = server.workspaces.current;
	struct workspace *workspace;
	size_t workspace_count = 0;
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		workspace_count += workspace->set == current->set;
	}
	uint16_t marker_width = workspace_count * (rect_width + padding) - padding;
	uint16_t width = margin * 2 + (marker_width < 200 ? 200 : marker_width);
	uint16_t height = margin * (hide_boxes ? 2 : 3) + rect_height + font_height(&rc.font_osd);

	cairo_t *cairo;
	cairo_surface_t *surface;

	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (!output_is_usable(output)) {
			continue;
		}
		if (current->set->output && current->set->output != output) {
			continue;   /* only the screen that switched */
		}
		struct lab_data_buffer *buffer = buffer_create_cairo(width, height,
			output->wlr_output->scale);
		if (!buffer) {
			wlr_log(WLR_ERROR, "Failed to allocate buffer for workspace OSD");
			continue;
		}

		cairo = cairo_create(buffer->surface);

		/* Background */
		set_cairo_color(cairo, theme->osd_bg_color);
		cairo_rectangle(cairo, 0, 0, width, height);
		cairo_fill(cairo);

		/* Border */
		set_cairo_color(cairo, theme->osd_border_color);
		struct wlr_fbox border_fbox = {
			.width = width,
			.height = height,
		};
		draw_cairo_border(cairo, border_fbox, theme->osd_border_width);

		/* Boxes */
		uint16_t x;
		if (!hide_boxes) {
			x = (width - marker_width) / 2;
			wl_list_for_each(workspace, &server.workspaces.all, link) {
				if (workspace->set != current->set) {
					continue;
				}
				bool active = workspace == current;
				set_cairo_color(cairo, rc.theme->osd_label_text_color);
				struct wlr_fbox fbox = {
					.x = x,
					.y = margin,
					.width = rect_width,
					.height = rect_height,
				};
				draw_cairo_border(cairo, fbox,
					theme->osd_workspace_switcher_boxes_border_width);
				if (active) {
					cairo_rectangle(cairo, x, margin,
						rect_width, rect_height);
					cairo_fill(cairo);
				}
				x += rect_width + padding;
			}
		}

		/* Text */
		set_cairo_color(cairo, rc.theme->osd_label_text_color);
		PangoLayout *layout = pango_cairo_create_layout(cairo);
		pango_context_set_round_glyph_positions(pango_layout_get_context(layout), false);
		pango_layout_set_ellipsize(layout, PANGO_ELLIPSIZE_END);

		/* Center workspace indicator on the x axis */
		int req_width = font_width(&rc.font_osd, current->name);
		req_width = MIN(req_width, width - 2 * margin);
		x = (width - req_width) / 2;
		if (!hide_boxes) {
			cairo_move_to(cairo, x, margin * 2 + rect_height);
		} else {
			cairo_move_to(cairo, x, (height - font_height(&rc.font_osd)) / 2.0);
		}
		PangoFontDescription *desc = font_to_pango_desc(&rc.font_osd);
		//pango_font_description_set_weight(desc, PANGO_WEIGHT_BOLD);
		pango_layout_set_font_description(layout, desc);
		pango_layout_set_width(layout, req_width * PANGO_SCALE);
		pango_font_description_free(desc);
		pango_layout_set_text(layout, current->name, -1);
		pango_cairo_show_layout(cairo, layout);

		g_object_unref(layout);
		surface = cairo_get_target(cairo);
		cairo_surface_flush(surface);
		cairo_destroy(cairo);

		if (!output->workspace_osd) {
			output->workspace_osd = lab_wlr_scene_buffer_create(
				&server.scene->tree, NULL);
		}
		/* Position the whole thing */
		struct wlr_box output_box;
		wlr_output_layout_get_box(server.output_layout,
			output->wlr_output, &output_box);
		int lx = output_box.x + (output_box.width - width) / 2;
		int ly = output_box.y + (output_box.height - height) / 2;
		wlr_scene_node_set_position(&output->workspace_osd->node, lx, ly);
		wlr_scene_buffer_set_buffer(output->workspace_osd, &buffer->base);
		wlr_scene_buffer_set_dest_size(output->workspace_osd,
			buffer->logical_width, buffer->logical_height);

		/* And finally drop the buffer so it will get destroyed on OSD hide */
		wlr_buffer_drop(&buffer->base);
	}
}

/* The nth desktop of a set, from 1, or NULL */
static struct workspace *
set_nth(struct workspace_set *set, int number)
{
	struct workspace *workspace;
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		if (workspace->set == set && --number == 0) {
			return workspace;
		}
	}
	return NULL;
}

/* How many desktops a set has */
static int
set_length(struct workspace_set *set)
{
	int length = 0;
	struct workspace *workspace;
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		length += workspace->set == set;
	}
	return length;
}

/* The nth desktop, or the first when there aren't that many any more */
static struct workspace *
set_nth_or_first(struct workspace_set *set, int number)
{
	struct workspace *workspace = set_nth(set, number);
	return workspace ? workspace : set_nth(set, 1);
}

static struct workspace *
workspace_find_by_name(struct workspace_set *set, const char *name)
{
	struct workspace *workspace;

	/* by index */
	size_t parsed_index = parse_workspace_index(name);
	if (parsed_index) {
		workspace = set_nth(set, parsed_index);
		if (workspace) {
			return workspace;
		}
	}

	/* by name */
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		if (workspace->set == set && !strcmp(workspace->name, name)) {
			return workspace;
		}
	}

	wlr_log(WLR_ERROR, "Workspace '%s' not found", name);
	return NULL;
}

static void
handle_ext_workspace_commit(struct wl_listener *listener, void *data)
{
	struct wlr_ext_workspace_v1_commit_event *event = data;

	struct wlr_ext_workspace_v1_request *req;
	wl_list_for_each(req, event->requests, link) {
		if (req->type == WLR_EXT_WORKSPACE_V1_REQUEST_ACTIVATE) {
			struct workspace *workspace = req->activate.workspace->data;
			workspaces_switch_to(workspace, /* update_focus */ true);
			wlr_log(WLR_INFO, "activating workspace %s", workspace->name);
		}
	}
}

/* Internal API */
static void
add_workspace(struct workspace_set *set, const char *name)
{
	struct workspace *workspace = znew(*workspace);
	workspace->set = set;
	workspace->name = xstrdup(name);
	workspace->tree = lab_wlr_scene_tree_create(server.workspace_tree);
	workspace->view_trees[VIEW_LAYER_ALWAYS_ON_BOTTOM] =
		lab_wlr_scene_tree_create(workspace->tree);
	workspace->view_trees[VIEW_LAYER_NORMAL] =
		lab_wlr_scene_tree_create(workspace->tree);
	workspace->view_trees[VIEW_LAYER_ALWAYS_ON_TOP] =
		lab_wlr_scene_tree_create(workspace->tree);
	wl_list_append(&server.workspaces.all, &workspace->link);
	wlr_scene_node_set_enabled(&workspace->tree->node, false);

	workspace->ext_workspace = wlr_ext_workspace_handle_v1_create(
		server.workspaces.ext_manager, /*id*/ NULL,
		EXT_WORKSPACE_HANDLE_V1_WORKSPACE_CAPABILITIES_ACTIVATE);
	workspace->ext_workspace->data = workspace;
	wlr_ext_workspace_handle_v1_set_group(
		workspace->ext_workspace, set->ext_group);
	wlr_ext_workspace_handle_v1_set_name(workspace->ext_workspace, name);
}

static struct workspace *
get_neighbor(struct workspace *current, bool wrap, int step)
{
	int number = workspace_number(current) + step;
	struct workspace *target = number > 0
		? set_nth(current->set, number) : NULL;
	if (target || !wrap) {
		return target;
	}
	/* Roll over */
	return set_nth(current->set, step > 0 ? 1 : set_length(current->set));
}

static bool
workspace_has_views(struct workspace *workspace)
{
	struct view *view;

	for_each_view(view, &server.views, LAB_VIEW_CRITERIA_NO_OMNIPRESENT) {
		if (view->workspace == workspace) {
			return true;
		}
	}
	return false;
}

static struct workspace *
get_adjacent_occupied(struct workspace *current, bool wrap, int step)
{
	struct workspace *target = current;
	while (true) {
		target = get_neighbor(target, wrap, step);
		if (!target || target == current) {
			return NULL;   /* no occupied workspace found */
		}
		if (workspace_has_views(target)) {
			return target;
		}
	}
}

static int
_osd_handle_timeout(void *data)
{
	struct seat *seat = data;
	workspaces_osd_hide(seat);
	/* Don't re-check */
	return 0;
}

static void
_osd_show(void)
{
	if (!rc.workspace_config.popuptime) {
		return;
	}

	_osd_update();
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (output_is_usable(output) && output->workspace_osd
				&& output->workspace_osd->buffer) {
			wlr_scene_node_set_enabled(&output->workspace_osd->node, true);
		}
	}
	if (keyboard_get_all_modifiers(&server.seat)) {
		/* Hidden by release of all modifiers */
		server.seat.workspace_osd_shown_by_modifier = true;
	} else {
		/* Hidden by timer */
		if (!server.seat.workspace_osd_timer) {
			server.seat.workspace_osd_timer = wl_event_loop_add_timer(
				server.wl_event_loop, _osd_handle_timeout, &server.seat);
		}
		wl_event_source_timer_update(server.seat.workspace_osd_timer,
			rc.workspace_config.popuptime);
	}
}

static void
show_workspace(struct workspace *workspace, bool shown)
{
	wlr_scene_node_set_enabled(&workspace->tree->node, shown);
	wlr_ext_workspace_handle_v1_set_active(workspace->ext_workspace, shown);
}

/* A new row of desktops, as many as configured. None is shown yet. */
static struct workspace_set *
add_set(void)
{
	struct workspace_set *set = znew(*set);
	set->ext_group = wlr_ext_workspace_group_handle_v1_create(
		server.workspaces.ext_manager, /*caps*/ 0);
	wl_list_append(&server.workspaces.sets, &set->link);

	struct workspace_config *conf;
	wl_list_for_each(conf, &rc.workspace_config.workspaces, link) {
		add_workspace(set, conf->name);
	}
	return set;
}

/* Public API */
bool
workspace_is_shown(struct workspace *workspace)
{
	return workspace == workspace->set->current;
}

int
workspace_number(struct workspace *workspace)
{
	int number = 0;
	struct workspace *other;
	wl_list_for_each(other, &server.workspaces.all, link) {
		number += other->set == workspace->set;
		if (other == workspace) {
			break;
		}
	}
	return number;
}

void
workspaces_init(void)
{
	server.workspaces.ext_manager = wlr_ext_workspace_manager_v1_create(
		server.wl_display, EXT_WORKSPACES_VERSION);

	server.workspaces.on_ext_manager.commit.notify = handle_ext_workspace_commit;
	wl_signal_add(&server.workspaces.ext_manager->events.commit,
		&server.workspaces.on_ext_manager.commit);

	wl_list_init(&server.workspaces.all);
	wl_list_init(&server.workspaces.sets);
	wl_list_init(&server.workspaces.away);
	server.workspaces.per_output = rc.workspace_config.per_output;

	/* With desktops per screen the first screen takes this set */
	struct workspace_set *set = add_set();

	/*
	 * After adding workspaces, check if there is an initial workspace
	 * selected and set that as the initial workspace.
	 */
	char *initial_name = rc.workspace_config.initial_workspace_name;
	struct workspace *initial = NULL;
	struct workspace *first = wl_container_of(
		server.workspaces.all.next, first, link);

	if (initial_name) {
		initial = workspace_find_by_name(set, initial_name);
	}
	if (!initial) {
		initial = first;
	}

	show_workspace(initial, true);
	set->current = initial;
	server.workspaces.current = initial;
}

/* The desktop in use: with desktops per screen, the one of the screen in use */
static void
make_current(struct workspace *workspace)
{
	if (server.workspaces.current == workspace) {
		return;
	}
	server.workspaces.current = workspace;
	if (server.workspaces.per_output) {
		/* A window that reaches onto the next screen lies on top there */
		wlr_scene_node_raise_to_top(&workspace->tree->node);
	}
}

void
workspaces_focus_topmost(struct workspace *workspace)
{
	if (!server.workspaces.per_output) {
		desktop_focus_topmost_view();
		return;
	}
	/* Stay on this screen, even when nothing is open on it */
	struct view *view;
	for_each_view(view, &server.views, LAB_VIEW_CRITERIA_CURRENT_WORKSPACE) {
		if (view->workspace->set == workspace->set && !view->minimized) {
			desktop_focus_view(view, /*raise*/ true);
			return;
		}
	}
	seat_focus_surface(&server.seat, NULL);
}

/*
 * update_focus should normally be set to true. It is set to false only
 * when this function is called from desktop_focus_view(), in order to
 * avoid unnecessary extra focus changes and possible recursion.
 */
void
workspaces_switch_to(struct workspace *target, bool update_focus)
{
	assert(target);
	struct workspace_set *set = target->set;
	if (target == set->current) {
		make_current(target);
		return;
	}

	/* Disable the old workspace */
	wlr_scene_node_set_enabled(&set->current->tree->node, false);
	wlr_ext_workspace_handle_v1_set_active(
		set->current->ext_workspace, false);

	/*
	 * Move Omnipresent views to new workspace.
	 * Not using for_each_view() since it skips views that
	 * view_is_focusable() returns false (e.g. Conky).
	 */
	struct view *view;
	wl_list_for_each_reverse(view, &server.views, link) {
		if (view->visible_on_all_workspaces
				&& view->workspace->set == set) {
			view_move_to_workspace(view, target);
		}
	}

	/* Enable the new workspace */
	wlr_scene_node_set_enabled(&target->tree->node, true);

	/* Save the last visited workspace */
	set->last = set->current;
	server.workspaces.last = set->last;

	/* Make sure new views will spawn on the new workspace */
	set->current = target;
	make_current(target);

	struct view *grabbed_view = server.grabbed_view;
	if (grabbed_view && grabbed_view->workspace->set == set) {
		view_move_to_workspace(grabbed_view, target);
	}

	/*
	 * Make sure we are focusing what the user sees. Only refocus if
	 * the focus is not already on an omnipresent view.
	 */
	if (update_focus) {
		struct view *active_view = server.active_view;
		if (!(active_view && active_view->visible_on_all_workspaces
				&& active_view->workspace->set == set)) {
			workspaces_focus_topmost(target);
		}
	}

	/* And finally show the OSD */
	_osd_show();

	/*
	 * Make sure we are not carrying around a
	 * cursor image from the previous desktop
	 */
	cursor_update_focus();

	/* Ensure that only currently visible fullscreen windows hide the top layer */
	desktop_update_top_layer_visibility();

	wlr_ext_workspace_handle_v1_set_active(target->ext_workspace, true);

	show_desktop_reset();
}

void
workspaces_osd_hide(struct seat *seat)
{
	assert(seat);
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (!output->workspace_osd) {
			continue;
		}
		wlr_scene_node_set_enabled(&output->workspace_osd->node, false);
		wlr_scene_buffer_set_buffer(output->workspace_osd, NULL);
	}
	seat->workspace_osd_shown_by_modifier = false;

	/* Update the cursor focus in case it was on top of the OSD before */
	cursor_update_focus();
}

struct workspace *
workspaces_find(struct workspace *anchor, const char *name, bool wrap)
{
	assert(anchor);
	if (!name) {
		return NULL;
	}
	if (!strcasecmp(name, "current")) {
		return anchor;
	} else if (!strcasecmp(name, "last")) {
		return anchor->set->last;
	} else if (!strcasecmp(name, "left")) {
		return get_neighbor(anchor, wrap, -1);
	} else if (!strcasecmp(name, "right")) {
		return get_neighbor(anchor, wrap, 1);
	} else if (!strcasecmp(name, "left-occupied")) {
		return get_adjacent_occupied(anchor, wrap, -1);
	} else if (!strcasecmp(name, "right-occupied")) {
		return get_adjacent_occupied(anchor, wrap, 1);
	}
	return workspace_find_by_name(anchor->set, name);
}

static void
destroy_workspace(struct workspace *workspace)
{
	wlr_scene_node_destroy(&workspace->tree->node);
	zfree(workspace->name);
	wl_list_remove(&workspace->link);

	wlr_ext_workspace_handle_v1_destroy(workspace->ext_workspace);
	free(workspace);
}

static struct workspace_set *
set_for_output(struct output *output)
{
	struct workspace_set *set;
	if (output) {
		wl_list_for_each(set, &server.workspaces.sets, link) {
			if (set->output == output) {
				return set;
			}
		}
	}
	return NULL;
}

struct workspace *
workspaces_for_output(struct output *output)
{
	if (server.workspaces.per_output) {
		struct workspace_set *set = set_for_output(output);
		if (set) {
			return set->current;
		}
	}
	return server.workspaces.current;
}

struct workspace *
workspaces_at_cursor(void)
{
	return server.workspaces.per_output
		? workspaces_for_output(output_nearest_to_cursor())
		: server.workspaces.current;
}

static void
destroy_set(struct workspace_set *set)
{
	struct workspace *workspace, *tmp;
	wl_list_for_each_safe(workspace, tmp, &server.workspaces.all, link) {
		if (workspace->set == set) {
			if (server.workspaces.last == workspace) {
				server.workspaces.last = NULL;
			}
			destroy_workspace(workspace);
		}
	}
	wlr_ext_workspace_group_handle_v1_destroy(set->ext_group);
	wl_list_remove(&set->link);
	zfree(set->output_name);
	free(set);
}

static void
forget_away(struct away_screen *away)
{
	wl_list_remove(&away->link);
	zfree(away->output_name);
	free(away);
}

static void
forget_home(struct view *view)
{
	zfree(view->home.output_name);
	view->home.desktop = 0;
}

/* The set shows its desktop with that number, without any of the switching */
static void
set_show(struct workspace_set *set, int number)
{
	struct workspace *workspace = set_nth_or_first(set, number);
	if (set->current == workspace) {
		return;
	}
	if (set->current) {
		show_workspace(set->current, false);
	}
	set->current = workspace;
	show_workspace(workspace, true);
}

static void
set_attach(struct workspace_set *set, struct output *output)
{
	set->output = output;
	if (!set->output_name
			|| strcmp(set->output_name, output->wlr_output->name)) {
		xstrdup_replace(set->output_name, output->wlr_output->name);
	}
	wlr_ext_workspace_group_handle_v1_output_enter(
		set->ext_group, output->wlr_output);
}

/* A screen gets its desktops: the ones it had, or new ones */
static void
give_output_a_set(struct output *output, int number)
{
	const char *name = output->wlr_output->name;
	struct workspace_set *set, *spare = NULL;
	bool any_output = false;
	wl_list_for_each(set, &server.workspaces.sets, link) {
		if (set->output) {
			any_output = true;
		} else if (set->output_name && !strcmp(set->output_name, name)) {
			set_attach(set, output);
			return;
		} else {
			spare = set;
		}
	}
	if (spare && !any_output) {
		/* Every screen was away: this one shows what the last one did */
		set_attach(spare, output);
		return;
	}
	struct away_screen *away, *tmp;
	wl_list_for_each_safe(away, tmp, &server.workspaces.away, link) {
		if (!strcmp(away->output_name, name)) {
			number = away->desktop;
			forget_away(away);
		}
	}
	set = add_set();
	set_show(set, number);
	set_attach(set, output);
}

void
workspaces_output_added(struct output *output)
{
	if (server.workspaces.per_output) {
		if (!set_for_output(output)) {
			give_output_a_set(output, 1);
		}
		return;
	}
	wlr_ext_workspace_group_handle_v1_output_enter(
		server.workspaces.current->set->ext_group, output->wlr_output);
}

/*
 * The set of a screen that's gone stays until its windows have moved
 * (workspaces_outputs_arranged()), or until a screen comes when it was the
 * only one.
 */
void
workspaces_output_removed(struct output *output)
{
	struct workspace_set *set = server.workspaces.per_output
		? set_for_output(output) : server.workspaces.current->set;
	if (!set) {
		return;
	}
	wlr_ext_workspace_group_handle_v1_output_leave(
		set->ext_group, output->wlr_output);
	set->output = NULL;
}

/* A window changed screens: it goes to the desktop that screen shows */
void
workspaces_view_output_changed(struct view *view)
{
	tiling_schedule();
	if (!server.workspaces.per_output || !view->scene_tree || !view->workspace
			|| view->adjusting_for_layout_change) {
		return;
	}
	struct workspace_set *set = set_for_output(view->output);
	if (!set || view->workspace->set == set) {
		return;
	}
	forget_home(view);
	view_move_to_workspace(view, set->current);
	if (server.active_view == view) {
		make_current(set->current);
	}
}

/* Screens came or went and the windows have moved: their desktops follow */
void
workspaces_outputs_arranged(void)
{
	if (!server.workspaces.per_output) {
		return;
	}

	struct workspace_set *set, *tmp, *fallback = NULL;
	bool any_away = false;
	wl_list_for_each(set, &server.workspaces.sets, link) {
		if (!set->output) {
			any_away = true;
		} else if (!fallback || set == server.workspaces.current->set) {
			fallback = set;
		}
	}
	if (!fallback) {
		return;   /* no screen at all: everything waits as it is */
	}

	/* Back to front, so that they keep their order */
	struct view *view;
	wl_list_for_each_reverse(view, &server.views, link) {
		struct workspace_set *from = view->workspace->set;
		set = set_for_output(view->output);
		if (!set) {
			set = from->output ? from : fallback;
		}
		if (set == from) {
			continue;
		}
		struct workspace *to = set->current;
		if (view->home.output_name && set->output_name
				&& !strcmp(view->home.output_name, set->output_name)) {
			to = set_nth_or_first(set, view->home.desktop);
			forget_home(view);
		} else if (!from->output) {
			/*
			 * What you could see stays in sight, the rest goes to
			 * the desktop with the same number
			 */
			int number = workspace_number(view->workspace);
			if (!workspace_is_shown(view->workspace)) {
				to = set_nth_or_first(set, number);
			}
			if (!view->home.output_name && from->output_name) {
				view->home.output_name = xstrdup(from->output_name);
				view->home.desktop = number;
			}
		}
		if (view->visible_on_all_workspaces) {
			to = set->current;
		}
		view_move_to_workspace(view, to);
	}
	if (!any_away) {
		return;
	}

	overlay_finish(&server.seat);
	wl_list_for_each_safe(set, tmp, &server.workspaces.sets, link) {
		if (set->output) {
			continue;
		}
		if (set->output_name) {
			struct away_screen *away = znew(*away);
			away->output_name = xstrdup(set->output_name);
			away->desktop = workspace_number(set->current);
			wl_list_append(&server.workspaces.away, &away->link);
		}
		if (server.workspaces.current->set == set) {
			make_current(fallback->current);
		}
		destroy_set(set);
	}
	desktop_update_top_layer_visibility();
}

/* Desktops of its own for each screen, or the same ones for all: live */
static void
set_per_output(bool per_output)
{
	struct output *output;
	struct view *view;
	struct workspace_set *keep = server.workspaces.current->set;
	int number = workspace_number(server.workspaces.current);
	server.workspaces.per_output = per_output;
	overlay_finish(&server.seat);

	if (per_output) {
		/*
		 * Every screen starts with the desktops there were and shows
		 * the same one, so nothing moves
		 */
		wl_list_for_each(output, &server.outputs, link) {
			if (!output->scene_output) {
				continue;
			}
			wlr_ext_workspace_group_handle_v1_output_leave(
				keep->ext_group, output->wlr_output);
		}
		wl_list_for_each(output, &server.outputs, link) {
			if (output->scene_output) {
				give_output_a_set(output, number);
			}
		}
		wl_list_for_each_reverse(view, &server.views, link) {
			struct workspace_set *set = set_for_output(view->output);
			if (set && set != view->workspace->set) {
				view_move_to_workspace(view, set_nth_or_first(set,
					workspace_number(view->workspace)));
			}
		}
		make_current(workspaces_for_output(server.active_view
			? server.active_view->output : output_nearest_to_cursor()));
	} else {
		/*
		 * Every window keeps its desktop's number. The screen in use
		 * decides which desktop shows.
		 */
		wl_list_for_each_reverse(view, &server.views, link) {
			forget_home(view);
			if (view->visible_on_all_workspaces) {
				view_move_to_workspace(view, keep->current);
			} else if (view->workspace->set != keep) {
				view_move_to_workspace(view, set_nth_or_first(keep,
					workspace_number(view->workspace)));
			}
		}
		struct workspace_set *set, *tmp;
		wl_list_for_each_safe(set, tmp, &server.workspaces.sets, link) {
			if (set != keep) {
				destroy_set(set);
			}
		}
		struct away_screen *away, *away_tmp;
		wl_list_for_each_safe(away, away_tmp,
				&server.workspaces.away, link) {
			forget_away(away);
		}
		zfree(keep->output_name);
		keep->output = NULL;
		wl_list_for_each(output, &server.outputs, link) {
			if (output->scene_output) {
				wlr_ext_workspace_group_handle_v1_output_enter(
					keep->ext_group, output->wlr_output);
			}
		}
	}

	view = server.active_view;
	if (view && !workspace_is_shown(view->workspace)) {
		desktop_focus_topmost_view();
	}
	desktop_update_top_layer_visibility();
	cursor_update_focus();
	wlr_log(WLR_INFO, "firebox: %s", per_output
		? "each screen has its own desktops" : "every screen has the same desktops");
}

/* Names, and more or fewer desktops, for one set */
static void
reconfigure_set(struct workspace_set *set)
{
	int number = 0;
	struct workspace *workspace;
	struct workspace_config *conf;
	wl_list_for_each(conf, &rc.workspace_config.workspaces, link) {
		workspace = set_nth(set, ++number);
		if (!workspace) {
			/* # of configured workspaces increased */
			wlr_log(WLR_DEBUG, "Adding workspace \"%s\"",
				conf->name);
			add_workspace(set, conf->name);
		} else if (strcmp(workspace->name, conf->name)) {
			/* Workspace is renamed */
			wlr_log(WLR_DEBUG, "Renaming workspace \"%s\" to \"%s\"",
				workspace->name, conf->name);
			xstrdup_replace(workspace->name, conf->name);
			wlr_ext_workspace_handle_v1_set_name(
				workspace->ext_workspace, workspace->name);
		}
	}

	if (!set_nth(set, number + 1)) {
		return;
	}

	/* # of configured workspaces decreased */
	overlay_finish(&server.seat);
	struct workspace *first_workspace = set_nth(set, 1);

	while ((workspace = set_nth(set, number + 1))) {
		wlr_log(WLR_DEBUG, "Destroying workspace \"%s\"",
			workspace->name);

		struct view *view;
		wl_list_for_each(view, &server.views, link) {
			if (view->workspace == workspace) {
				view_move_to_workspace(view, first_workspace);
			}
		}

		if (set->current == workspace) {
			/* Focus only follows on the screen in use */
			bool in_use = server.workspaces.current == workspace;
			struct workspace *current = server.workspaces.current;
			workspaces_switch_to(first_workspace, in_use);
			if (!in_use) {
				make_current(current);
			}
		}
		if (set->last == workspace) {
			set->last = first_workspace;
		}
		if (server.workspaces.last == workspace) {
			server.workspaces.last = first_workspace;
		}
		destroy_workspace(workspace);
	}
}

void
workspaces_reconfigure(void)
{
	/*
	 * Compare actual workspace list with the new desired configuration to:
	 *   - Update names
	 *   - Add workspaces if more workspaces are desired
	 *   - Destroy workspaces if fewer workspace are desired
	 */
	struct workspace_set *set;
	wl_list_for_each(set, &server.workspaces.sets, link) {
		reconfigure_set(set);
	}
	if (rc.workspace_config.per_output != server.workspaces.per_output) {
		set_per_output(rc.workspace_config.per_output);
	}
}

void
workspaces_destroy(void)
{
	struct workspace_set *set, *tmp;
	wl_list_for_each_safe(set, tmp, &server.workspaces.sets, link) {
		destroy_set(set);
	}
	struct away_screen *away, *away_tmp;
	wl_list_for_each_safe(away, away_tmp, &server.workspaces.away, link) {
		forget_away(away);
	}
	assert(wl_list_empty(&server.workspaces.all));
	wl_list_remove(&server.workspaces.on_ext_manager.commit.link);
}
