// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox: windows grouped as tabs (Hearth's Settings > Windows & desktops >
 * Group windows as tabs).
 *
 * Drag a window by its title bar and rest it on another one's: after a moment
 * "Group as tabs" shows there, and letting go puts both in one frame, with a
 * tab each along the title bar. The window menu's "Group with…" does the same.
 * Click a tab to see it, middle-click to close it, drag it along the bar to
 * change the order and off the bar to take it out. Super+` and Super+Shift+`
 * go to the next and the previous one.
 *
 * How it works: one window of a group is shown, the others are hidden (their
 * tab_hidden is set, their scene tree disabled) but stay on every list, so the
 * bar and Alt+Tab have them all. Everything that's done to the frame is done
 * to the shown window; the hidden ones are given the same place, size, snap,
 * desktop and layer once it settles, and again just before they're shown.
 * A window that draws its own title bar gets Firebox's above it, for the tabs,
 * while it's in a group.
 */
#include "window-tabs.h"
#include <assert.h>
#include <linux/input-event-codes.h>
#include <string.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_cursor.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>
#include <scenefx/types/wlr_scene.h>
#include "common/mem.h"
#include "common/scene-helpers.h"
#include "common/string-helpers.h"
#include "config/rcxml.h"
#include "input/keyboard.h"
#include "labwc.h"
#include "output.h"
#include "regions.h"
#include "scaled-buffer/scaled-font-buffer.h"
#include "scaled-buffer/scaled-icon-buffer.h"
#include "ssd.h"
#include "ssd-internal.h"
#include "theme.h"
#include "view.h"
#include "window-memory.h"
#include "window-rules.h"
#include "workspaces.h"

#define TABS_MAX 16
#define HINT_MS 450        /* resting on a title bar this long offers to group */
#define OWN_TITLEBAR 36    /* a window's own title bar, about */
#define TAKE_OUT 12        /* this far off the bar takes a tab out */

struct tab_group {
	struct wl_list members;          /* view.tab_link, left to right */
	struct view *shown;
	struct wl_event_source *follow;  /* idle: the hidden ones go where the shown one is */
};

/* The tabs in a title bar, once for each of its two states (in use, and not) */
struct tab_strip {
	struct wlr_scene_tree *trees[2];
	struct wlr_scene_rect *backs[2];
	int x, width, tab_width, nr_tabs, active;
	char *titles[TABS_MAX];
	struct view *views[TABS_MAX];
};

/* A tab being dragged along its bar */
static struct view *held;

/* A window being dragged over another's title bar */
static struct {
	struct view *target;
	bool offered;
	struct wl_event_source *timer;
	struct wlr_scene_tree *tree;
} hint;

static bool changing;   /* in the middle of a change to a group: its own moves aren't followed */

/* ---------------------------------------------------------------- the group */

static int
count(struct tab_group *group)
{
	return wl_list_length(&group->members);
}

static struct view *
neighbor(struct view *view, int direction)
{
	struct tab_group *group = view->tabs;
	struct wl_list *link = direction > 0 ? view->tab_link.next : view->tab_link.prev;
	if (link == &group->members) {
		link = direction > 0 ? link->next : link->prev;
	}
	struct view *other = wl_container_of(link, other, tab_link);
	return other;
}

static bool
same_snap(struct view *a, struct view *b)
{
	const char *ra = a->tiled_region ? a->tiled_region->name : a->tiled_region_evacuate;
	const char *rb = b->tiled_region ? b->tiled_region->name : b->tiled_region_evacuate;
	return a->maximized == b->maximized && a->tiled == b->tiled
		&& a->output == b->output && str_equal(ra, rb);
}

/* Gives one window of a group the frame of another: both have Firebox's title bar, so their sizes are the same */
static void
follow_frame(struct view *from, struct view *to)
{
	if (from->visible_on_all_workspaces != to->visible_on_all_workspaces) {
		view_toggle_visible_on_all_workspaces(to);
	}
	view_move_to_workspace(to, from->workspace);
	view_set_layer(to, from->layer);
	if (!output_is_usable(from->output) || from->fullscreen || to->fullscreen
			|| wlr_box_empty(&from->pending)) {
		return;
	}
	if (view_is_floating(from) && view_is_floating(to)) {
		to->output = from->output;
	} else if (!same_snap(from, to)) {
		if (to->maximized != VIEW_AXIS_NONE) {
			view_set_maximized(to, VIEW_AXIS_NONE);
		}
		if (view_is_tiled(to)) {
			view_set_untiled(to);
		}
		view_set_output(to, from->output);
		if (from->maximized != VIEW_AXIS_NONE) {
			view_maximize(to, from->maximized);
		} else if (from->tiled_region) {
			view_snap_to_region(to, from->tiled_region);
		} else if (from->tiled) {
			view_snap_to_edge(to, from->tiled, /*across_outputs*/ false,
				/*combine*/ false);
		}
	}
	if (!wlr_box_equal(&from->pending, &to->pending)) {
		view_move_resize(to, from->pending);
	}
	to->natural_geometry = from->natural_geometry;
}

static void
handle_follow(void *data)
{
	struct tab_group *group = data;
	group->follow = NULL;
	if (server.grabbed_view == group->shown
			&& (server.input_mode == LAB_INPUT_STATE_MOVE
				|| server.input_mode == LAB_INPUT_STATE_RESIZE)) {
		return;   /* window_tabs_drag_end() comes back to it */
	}
	changing = true;
	struct view *view;
	wl_list_for_each(view, &group->members, tab_link) {
		if (view != group->shown) {
			follow_frame(group->shown, view);
		}
	}
	changing = false;
}

void
window_tabs_frame_changed(struct view *view)
{
	struct tab_group *group = view->tabs;
	if (!group || group->shown != view || changing || group->follow) {
		return;
	}
	group->follow = wl_event_loop_add_idle(server.wl_event_loop, handle_follow, group);
}

/* A window with its own shadow and title bar shows only its real part under the tabs */
void
window_tabs_committed(struct view *view)
{
	if (view->tabs && view->type == LAB_XDG_SHELL_VIEW && view->content_tree
			&& view->tab_own_ssd_mode == LAB_SSD_MODE_NONE) {
		struct wlr_box box = xdg_surface_from_view(view)->geometry;
		wlr_scene_subsurface_tree_set_clip(&view->content_tree->node, &box);
	}
}

/* Firebox's title bar on, or the window's own way again; the whole frame stays as big as it was */
static void
set_frame(struct view *view, enum lab_ssd_mode mode)
{
	struct border before = ssd_thickness(view);
	bool floating = view_is_floating(view);
	view_set_shade(view, false);
	view_set_ssd_mode(view, mode);
	struct border after = ssd_thickness(view);
	int top = after.top - before.top, left = after.left - before.left;
	int right = after.right - before.right, bottom = after.bottom - before.bottom;
	if (!floating || !(top | left | right | bottom) || wlr_box_empty(&view->pending)) {
		return;
	}
	struct wlr_box box = view->pending;
	box.x += left;
	box.y += top;
	box.width -= left + right;
	box.height -= top + bottom;
	view_adjust_size(view, &box.width, &box.height);
	view_move_resize(view, box);
}

enum lab_ssd_mode
window_tabs_ssd_mode(struct view *view, enum lab_ssd_mode mode)
{
	if (!view->tabs) {
		return mode;
	}
	/* what the app asks for now is what it gets once it's out of the group */
	view->tab_own_ssd_mode = mode;
	return LAB_SSD_MODE_FULL;
}

static void
draw(struct tab_group *group)
{
	if (group && group->shown->ssd) {
		window_tabs_draw(group->shown->ssd);
	}
}

/* Swaps which window of the group is seen. No focus is changed here. */
static void
show(struct view *view)
{
	struct tab_group *group = view->tabs;
	struct view *old = group->shown;
	if (old == view) {
		return;
	}
	if (server.grabbed_view == old) {
		interactive_cancel(old);
	}
	changing = true;
	if (old->fullscreen) {
		view_set_fullscreen(old, false);
	}
	follow_frame(old, view);
	/* just where the old one was in the pile */
	wl_list_remove(&view->link);
	wl_list_insert(old->link.prev, &view->link);
	if (view->scene_tree->node.parent == old->scene_tree->node.parent) {
		wlr_scene_node_place_above(&view->scene_tree->node, &old->scene_tree->node);
	}
	group->shown = view;
	view->tab_hidden = false;
	old->tab_hidden = true;
	/* the new one first: never a moment with neither */
	view_update_visibility(view);
	view_update_visibility(old);
	changing = false;
	if (old->ssd) {
		window_tabs_draw(old->ssd);   /* takes its tabs away */
	}
	draw(group);
	desktop_update_top_layer_visibility();
	cursor_update_focus();
}

void
window_tabs_show(struct view *view)
{
	if (view->tabs) {
		show(view);
	}
}

static void
group_free(struct tab_group *group)
{
	if (group->follow) {
		wl_event_source_remove(group->follow);
	}
	free(group);
}

/* Undoes what being in a group did to one window */
static void
let_go(struct view *view, bool closing)
{
	wl_list_remove(&view->tab_link);
	view->tabs = NULL;
	view->tab_hidden = false;
	if (held == view) {
		held = NULL;
	}
	if (view->ssd) {
		window_tabs_draw(view->ssd);
	}
	if (closing) {
		return;
	}
	if (view->type == LAB_XDG_SHELL_VIEW && view->content_tree) {
		wlr_scene_subsurface_tree_set_clip(&view->content_tree->node, NULL);
	}
	if (view->ssd_mode != view->tab_own_ssd_mode) {
		set_frame(view, view->tab_own_ssd_mode);
	}
	view_update_visibility(view);
}

/* Returns the window that's shown in its place, if the group goes on or one window is left of it */
static struct view *
take_out(struct view *view, bool closing)
{
	struct tab_group *group = view->tabs;
	struct view *next = neighbor(view, view->tab_link.next == &group->members ? -1 : 1);
	if (next == view) {
		next = NULL;
	}
	bool was_shown = group->shown == view;
	if (was_shown && next) {
		show(next);
	}
	let_go(view, closing);
	if (count(group) <= 1) {
		struct view *last = group->shown;
		if (group->follow) {
			wl_event_source_remove(group->follow);
			group->follow = NULL;
		}
		if (last && last != view) {
			let_go(last, /*closing*/ false);
		}
		group_free(group);
	} else {
		draw(group);
	}
	return was_shown ? next : NULL;
}

struct view *
window_tabs_closed(struct view *view)
{
	if (hint.target == view) {
		window_tabs_drag_over(NULL);
	}
	if (held == view) {
		held = NULL;
	}
	return view->tabs ? take_out(view, /*closing*/ true) : NULL;
}

static struct view *
root_of(struct view *view)
{
	return view->impl->get_root ? view->impl->get_root(view) : view;
}

/* A normal window of its own that can be moved about */
static bool
can_group(struct view *view)
{
	return view->mapped && !view->fullscreen && root_of(view) == view
		&& output_is_usable(view->output) && !wlr_box_empty(&view->pending)
		&& !places_left_alone(view->app_id)
		&& !view_has_strut_partial(view)
		&& !(view->impl->contains_window_type
			&& view->impl->contains_window_type(view, LAB_WINDOW_TYPE_DIALOG))
		&& window_rules_get_property(view, "fixedPosition") != LAB_PROP_TRUE
		&& window_rules_get_property(view, "serverDecoration") != LAB_PROP_FALSE;
}

bool
window_tabs_can_join(struct view *onto, struct view *view)
{
	return window_settings()->tabs && onto && view && onto != view
		&& (!onto->tabs || onto->tabs != view->tabs)
		&& can_group(onto) && can_group(view)
		&& (onto->tabs ? count(onto->tabs) : 1)
			+ (view->tabs ? count(view->tabs) : 1) <= TABS_MAX;
}

static void
add(struct tab_group *group, struct view *view, struct wl_list *after)
{
	view->tab_own_ssd_mode = view->ssd_mode;
	view->tabs = group;
	view->tab_hidden = view != group->shown;
	wl_list_insert(after, &view->tab_link);
	if (view->ssd_mode != LAB_SSD_MODE_FULL) {
		enum lab_ssd_mode own = view->tab_own_ssd_mode;
		set_frame(view, LAB_SSD_MODE_FULL);
		view->tab_own_ssd_mode = own;
		window_tabs_committed(view);
	}
}

void
window_tabs_join(struct view *onto, struct view *view)
{
	if (!window_tabs_can_join(onto, view)) {
		return;
	}
	if (onto->tab_hidden) {
		show(onto);
	}
	if (onto->minimized) {
		view_minimize(onto, false);
	}
	if (view->minimized) {
		view_minimize(view, false);
	}

	/* a group that's dropped on another comes along whole */
	struct view *coming[TABS_MAX];
	int nr = 0;
	if (view->tabs) {
		struct view *other;
		wl_list_for_each(other, &view->tabs->members, tab_link) {
			coming[nr++] = other;
		}
		for (int i = 0; i < nr; i++) {
			if (coming[i] != view && coming[i]->tabs) {
				take_out(coming[i], /*closing*/ false);
			}
		}
		assert(!view->tabs);
	} else {
		coming[nr++] = view;
	}

	changing = true;
	struct tab_group *group = onto->tabs;
	if (!group) {
		group = znew(*group);
		wl_list_init(&group->members);
		group->shown = onto;
		add(group, onto, &group->members);
	}
	struct wl_list *after = &onto->tab_link;
	for (int i = 0; i < nr; i++) {
		add(group, coming[i], after);
		after = &coming[i]->tab_link;
		follow_frame(onto, coming[i]);
		view_update_visibility(coming[i]);
	}
	changing = false;
	show(view);
	draw(group);
	desktop_focus_view(view, /*raise*/ true);
}

void
window_tabs_leave(struct view *view)
{
	if (!view->tabs) {
		return;
	}
	take_out(view, /*closing*/ false);
	if (view_is_floating(view)) {
		int step = rc.theme->titlebar_height + rc.theme->border_width + 5;
		view_move(view, view->pending.x + step, view->pending.y + step);
	}
	desktop_focus_view(view, /*raise*/ true);
}

void
window_tabs_step(struct view *view, int direction)
{
	if (!view || !view->tabs) {
		return;
	}
	struct view *next = neighbor(view->tabs->shown, direction);
	show(next);
	desktop_focus_view(next, /*raise*/ true);
}

struct view *
window_tabs_minimize(struct view *view, bool minimized)
{
	if (!view->tabs) {
		return view;
	}
	if (minimized) {
		return view->tabs->shown;
	}
	show(view);
	return view;
}

void
window_tabs_minimized(struct view *view)
{
	if (!view->tabs || view->tabs->shown != view) {
		return;
	}
	struct view *other;
	wl_list_for_each(other, &view->tabs->members, tab_link) {
		if (other == view || other->minimized == view->minimized) {
			continue;
		}
		if (other->impl->minimize) {
			other->impl->minimize(other, view->minimized);
		}
		other->minimized = view->minimized;
		wl_signal_emit_mutable(&other->events.minimized, NULL);
	}
}

void
window_tabs_title_changed(struct view *view)
{
	draw(view->tabs);
}

/* ---------------------------------------------------------------- the title bar */

static void
blend(const float *under, const float *over, float amount, float *out)
{
	for (int i = 0; i < 3; i++) {
		out[i] = under[i] * (1 - amount) + over[i] * amount;
	}
	out[3] = 1;
}

void
window_tabs_strip_free(struct ssd *ssd)
{
	struct tab_strip *strip = ssd->tabs;
	if (!strip) {
		return;
	}
	for (int i = 0; i < strip->nr_tabs; i++) {
		free(strip->titles[i]);
	}
	free(strip);
	ssd->tabs = NULL;
}

static void
draw_tab(struct wlr_scene_tree *parent, struct view *view, int x, int width,
		bool active, enum ssd_active_state state)
{
	struct theme *theme = rc.theme;
	int height = theme->titlebar_height;
	const float *bar = theme->window[state].title_bg.color;
	const float *text = theme->window[state].label_text_color;
	float back[4], line[4], label[4];
	blend(bar, text, active ? 0.18f : 0.05f, back);
	/* the shown tab stands out by its line too, not only by its shade */
	blend(theme->menu_items_active_bg_color, theme->menu_items_active_bg_color, 0, line);
	blend(text, back, active ? 0 : 0.18f, label);

	int inner = width - 2;
	if (inner <= 0) {
		return;
	}
	struct wlr_scene_rect *rect =
		lab_wlr_scene_rect_create(parent, inner, height - 3, back);
	wlr_scene_rect_set_corner_radius(rect, 5);
	wlr_scene_node_set_position(&rect->node, x, 2);
	if (active) {
		struct wlr_scene_rect *under = lab_wlr_scene_rect_create(parent, inner, 2, line);
		wlr_scene_node_set_position(&under->node, x, height - 2);
	}

	int left = 8, icon = MIN(16, height - 6);
	if (inner >= icon + 4) {
		struct scaled_icon_buffer *image = scaled_icon_buffer_create(parent, icon, icon);
		scaled_icon_buffer_set_view(image, view);
		int at = inner < icon + 2 * left ? (inner - icon) / 2 : left;
		wlr_scene_node_set_position(&image->scene_buffer->node, x + at,
			(height - icon) / 2);
		left += icon + 6;
	}
	int room = inner - left - 8;
	if (room >= 16) {
		struct font *font = state == SSD_ACTIVE && active
			? &rc.font_activewindow : &rc.font_inactivewindow;
		struct scaled_font_buffer *name = scaled_font_buffer_create(parent);
		scaled_font_buffer_update(name, *view->title ? view->title : view->app_id,
			room, font, label, back);
		wlr_scene_node_set_position(&name->scene_buffer->node, x + left,
			(height - name->height) / 2);
	}
}

/* The strip as it should be now. Drawn again only when something in it changed. */
void
window_tabs_draw(struct ssd *ssd)
{
	struct tab_group *group = ssd->view->tabs;
	struct tab_strip *strip = ssd->tabs;
	enum ssd_active_state state;
	int x = 0, width = 0;
	bool wanted = group && group->shown == ssd->view && ssd->titlebar.tree;
	if (wanted) {
		ssd_titlebar_free_area(ssd, &x, &width);
	}
	if (!wanted || width <= 0) {
		if (strip) {
			FOR_EACH_ACTIVE_STATE(state) {
				wlr_scene_node_destroy(&strip->trees[state]->node);
			}
			window_tabs_strip_free(ssd);
		}
		return;
	}

	int nr = count(group), tab_width = tabs_width(width, nr);
	if (strip && strip->nr_tabs == nr && strip->x == x && strip->tab_width == tab_width) {
		bool same = true;
		int i = 0;
		struct view *view;
		wl_list_for_each(view, &group->members, tab_link) {
			same = same && strip->views[i] == view
				&& !strcmp(strip->titles[i], view->title)
				&& (view != group->shown || strip->active == i);
			i++;
		}
		if (same) {
			if (strip->width != width) {
				strip->width = width;
				FOR_EACH_ACTIVE_STATE(state) {
					wlr_scene_rect_set_size(strip->backs[state], width,
						rc.theme->titlebar_height);
				}
			}
			return;
		}
	}

	if (strip) {
		FOR_EACH_ACTIVE_STATE(state) {
			wlr_scene_node_destroy(&strip->trees[state]->node);
		}
		window_tabs_strip_free(ssd);
	}
	strip = znew(*strip);
	ssd->tabs = strip;
	strip->x = x;
	strip->width = width;
	strip->tab_width = tab_width;
	FOR_EACH_ACTIVE_STATE(state) {
		strip->trees[state] =
			lab_wlr_scene_tree_create(ssd->titlebar.subtrees[state].tree);
		wlr_scene_node_set_position(&strip->trees[state]->node, x, 0);
		/* over the title, which the tabs stand in for */
		float bar[4];
		const float *color = rc.theme->window[state].title_bg.color;
		blend(color, color, 0, bar);
		strip->backs[state] = lab_wlr_scene_rect_create(strip->trees[state],
			width, rc.theme->titlebar_height, bar);
	}
	struct view *view;
	wl_list_for_each(view, &group->members, tab_link) {
		int i = strip->nr_tabs++;
		strip->views[i] = view;
		strip->titles[i] = xstrdup(view->title);
		if (view == group->shown) {
			strip->active = i;
		}
		FOR_EACH_ACTIVE_STATE(state) {
			draw_tab(strip->trees[state], view, i * tab_width, tab_width,
				view == group->shown, state);
		}
	}
}

/* ---------------------------------------------------------------- the mouse on the tabs */

/* The tab under the pointer; NULL: none. index: which one it is. */
static struct view *
tab_at_pointer(struct view *shown, int *index)
{
	struct tab_strip *strip = shown->ssd ? shown->ssd->tabs : NULL;
	if (!strip) {
		return NULL;
	}
	int x = (int)server.seat.cursor->x - shown->current.x - strip->x;
	int i = tabs_index(strip->width, strip->nr_tabs, x);
	if (index) {
		*index = i;
	}
	return i < 0 ? NULL : strip->views[i];
}

bool
window_tabs_press(struct cursor_context *ctx, uint32_t button)
{
	if (!ctx->view || !ctx->view->tabs || server.input_mode != LAB_INPUT_STATE_PASSTHROUGH
			|| (ctx->type != LAB_NODE_TITLEBAR && ctx->type != LAB_NODE_TITLE)
			|| keyboard_get_all_modifiers(&server.seat)) {
		return false;
	}
	struct view *tab = tab_at_pointer(ctx->view, NULL);
	if (!tab) {
		return false;
	}
	switch (button) {
	case BTN_LEFT:
		show(tab);
		desktop_focus_view(tab, /*raise*/ true);
		held = tab->tabs ? tab : NULL;
		return true;
	case BTN_MIDDLE:
		view_close(tab);
		return true;
	case BTN_RIGHT:
		/* the window menu is for the tab that was clicked */
		show(tab);
		desktop_focus_view(tab, /*raise*/ true);
		*ctx = get_cursor_context();
		return false;
	default:
		return false;
	}
}

/* The held tab is off the bar: it's a window of its own again, and goes on being dragged */
static void
drag_out(struct view *view)
{
	held = NULL;
	take_out(view, /*closing*/ false);
	if (!view_is_floating(view)) {
		struct wlr_box natural = view->natural_geometry;
		view_set_maximized(view, VIEW_AXIS_NONE);
		view_set_untiled(view);
		view_move_resize(view, natural);
	}
	double cursor_x = server.seat.cursor->x, cursor_y = server.seat.cursor->y;
	int width = view->pending.width > 0 ? view->pending.width : 400;
	int top = ssd_thickness(view).top;
	view_move(view, (int)cursor_x - MIN(120, width / 2),
		(int)cursor_y + (top > 0 ? top / 2 : -OWN_TITLEBAR / 2));
	desktop_focus_view(view, /*raise*/ true);
	server.grabbed_view = view;
	server.grab_x = cursor_x;
	server.grab_y = cursor_y;
	server.grab_box = view->pending;
	interactive_begin(view, LAB_INPUT_STATE_MOVE, LAB_EDGE_NONE);
}

bool
window_tabs_motion(void)
{
	if (!held) {
		return false;
	}
	struct view *view = held;
	if (!view->tabs || view->tabs->shown != view || !view->ssd || !view->ssd->tabs
			|| server.input_mode != LAB_INPUT_STATE_PASSTHROUGH) {
		held = NULL;
		return false;
	}
	struct tab_strip *strip = view->ssd->tabs;
	int x = (int)server.seat.cursor->x - view->current.x - strip->x;
	int y = (int)server.seat.cursor->y - view->current.y;
	if (y < -rc.theme->titlebar_height - TAKE_OUT || y > TAKE_OUT
			|| x < -4 * TAKE_OUT || x > strip->width + 4 * TAKE_OUT) {
		drag_out(view);
		return true;
	}
	int i;
	struct view *over = tab_at_pointer(view, &i);
	if (over && over != view) {
		/* past the other tab: it changes places with it */
		bool right = i > strip->active;
		wl_list_remove(&view->tab_link);
		wl_list_insert(right ? &over->tab_link : over->tab_link.prev, &view->tab_link);
		draw(view->tabs);
	}
	return true;
}

void
window_tabs_release(void)
{
	held = NULL;
}

/* ---------------------------------------------------------------- dropping a window on another's title bar */

static void
hint_hide(void)
{
	if (hint.tree) {
		wlr_scene_node_destroy(&hint.tree->node);
		hint.tree = NULL;
	}
	hint.offered = false;
}

static int
handle_hint(void *data)
{
	(void)data;
	if (!hint.target || hint.offered || server.input_mode != LAB_INPUT_STATE_MOVE
			|| !window_tabs_can_join(hint.target, server.grabbed_view)) {
		return 0;
	}
	struct theme *theme = rc.theme;
	struct wlr_box frame = ssd_max_extents(hint.target);
	int height = hint.target->ssd ? hint.target->current.y - frame.y : OWN_TITLEBAR;
	hint.tree = lab_wlr_scene_tree_create(&server.scene->tree);
	wlr_scene_node_set_position(&hint.tree->node, frame.x, frame.y);
	float back[4];
	blend(theme->menu_items_active_bg_color, theme->menu_items_active_bg_color, 0, back);
	struct wlr_scene_rect *rect =
		lab_wlr_scene_rect_create(hint.tree, frame.width, height, back);
	wlr_scene_rect_set_corner_radius(rect, 6);
	struct scaled_font_buffer *text = scaled_font_buffer_create(hint.tree);
	scaled_font_buffer_update(text, "Group as tabs", frame.width - 16,
		&rc.font_activewindow, theme->menu_items_active_text_color, back);
	wlr_scene_node_set_position(&text->scene_buffer->node,
		(frame.width - text->width) / 2, (height - text->height) / 2);
	hint.offered = true;
	return 0;
}

/* The window whose title bar is under the pointer, behind the one that's dragged */
static struct view *
titlebar_under_pointer(struct view *dragged)
{
	double x = server.seat.cursor->x, y = server.seat.cursor->y;
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (view == dragged || !view->mapped || view->minimized || view->tab_hidden
				|| (view->workspace != server.workspaces.current
					&& !view->visible_on_all_workspaces)
				|| root_of(view) == dragged) {
			continue;
		}
		struct wlr_box frame = ssd_max_extents(view);
		if (!wlr_box_contains_point(&frame, x, y)) {
			continue;
		}
		int bottom = view->ssd && view_titlebar_visible(view)
			? view->current.y : view->current.y + OWN_TITLEBAR;
		return y < bottom ? view : NULL;
	}
	return NULL;
}

void
window_tabs_drag_over(struct view *view)
{
	struct view *target = NULL;
	if (view && window_settings()->tabs) {
		target = titlebar_under_pointer(view);
		struct output *output;
		enum lab_edge edge1, edge2;
		if (target && (!window_tabs_can_join(target, view)
				/* the edge of the screen snaps */
				|| edge_from_cursor(&server.seat, &output, &edge1, &edge2))) {
			target = NULL;
		}
	}
	if (target == hint.target) {
		return;
	}
	hint_hide();
	hint.target = target;
	if (target && !hint.timer) {
		hint.timer = wl_event_loop_add_timer(server.wl_event_loop, handle_hint, NULL);
	}
	if (hint.timer) {
		wl_event_source_timer_update(hint.timer, target ? HINT_MS : 0);
	}
}

struct view *
window_tabs_drop_target(struct view *view)
{
	return hint.offered && window_tabs_can_join(hint.target, view) ? hint.target : NULL;
}

void
window_tabs_drag_end(struct view *view)
{
	if (hint.target) {
		window_tabs_drag_over(NULL);
	}
	window_tabs_frame_changed(view);
}

/* ---------------------------------------------------------------- settings */

static void
take_all_apart(void)
{
	struct view *view;
	bool again = true;
	while (again) {
		again = false;
		wl_list_for_each(view, &server.views, link) {
			if (view->tabs) {
				window_tabs_leave(view->tabs->shown);
				again = true;   /* the list's order changed */
				break;
			}
		}
	}
}

void
window_tabs_reconfigure(void)
{
	if (!window_settings()->tabs) {
		window_tabs_drag_over(NULL);
		take_all_apart();
	}
}

void
window_tabs_finish(void)
{
	hint_hide();
	hint.target = NULL;
	held = NULL;
	if (hint.timer) {
		wl_event_source_remove(hint.timer);
		hint.timer = NULL;
	}
}
