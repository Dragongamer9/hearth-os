// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox: automatic tiling, and snapped windows that are resized together
 * (see tiling.h; the arithmetic is in tiling-layout.c).
 *
 * Nothing is kept about which windows make up a layout: whenever something
 * changes (a window opens, closes, is minimized, changes desktop or screen...)
 * the tiles are worked out again once from the windows themselves, in an idle
 * callback. Without a desktop that tiles that callback is never asked for.
 */
#define _POSIX_C_SOURCE 200809L
#include "tiling.h"
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>
#include <wlr/types/wlr_cursor.h>
#include <scenefx/types/wlr_scene.h>
#include "common/border.h"
#include "common/macros.h"
#include "common/mem.h"
#include "config/rcxml.h"
#include "config/types.h"
#include "labwc.h"
#include "output.h"
#include "regions.h"
#include "ssd.h"
#include "view.h"
#include "window-rules.h"
#include "workspaces.h"

#if HAVE_XWAYLAND
#include <wlr/xwayland.h>
#include "xwayland.h"
#endif

/* Edges this close (besides the gap) count as the same line */
#define LINE_SLOP 4
/* How far the resize shortcut goes */
#define NUDGE 60
#define SAVE_AGAIN_MS 200
#define SAVE_TRIES 25

/* A line of tiling.conf */
struct tile_setting {
	struct wl_list link;
	char *key;
	enum tile_kind kind;
};

/* Column widths someone dragged, for one desktop on one screen */
struct tile_widths {
	struct wl_list link;
	char *key;
	enum tile_kind kind;
	int columns;
	double weights[TILE_MAX_COLUMNS];
};

/* The windows of one desktop on one screen, in order */
struct tile_group {
	int count;
	struct view **views;
	struct tile_box *mins;
	double *weights;
	struct tile_box *cells;
	struct tile_box area;
	enum tile_kind kind;
	char key[256];
};

static struct {
	struct wl_list settings;   /* struct tile_setting.link */
	struct wl_list widths;     /* struct tile_widths.link */
	enum tile_kind usual;      /* what the shortcut turns on */
	bool ready;
	bool settle;               /* tiling was just turned off somewhere */
	double next_order;
	struct wl_event_source *idle;

	/* Changes that still have to be written */
	struct wl_list unsaved;    /* struct tile_setting.link */
	bool usual_unsaved;
	int save_tries;
	struct wl_event_source *save_timer;
} tiling;

/* The edge being dragged */
static struct {
	bool active;
	bool snapped;              /* snapped windows, not tiles */
	enum lab_edge edges;
	int count;
	int index;
	struct view **views;
	struct tile_box *boxes;    /* as they were when it began */
	struct tile_box *mins;
	signed char *side_x, *side_y;
	struct workspace *workspace;
	struct output *output;
} drag;

/* ----------------------------------------------------------- which desktops */

static const char *
kind_name(enum tile_kind kind)
{
	return kind == TILE_MAIN ? "main" : kind == TILE_EVEN ? "even" : "off";
}

static bool
kind_parse(const char *name, enum tile_kind *kind)
{
	if (!strcasecmp(name, "main")) {
		*kind = TILE_MAIN;
	} else if (!strcasecmp(name, "even")) {
		*kind = TILE_EVEN;
	} else if (!strcasecmp(name, "off")) {
		*kind = TILE_OFF;
	} else {
		return false;
	}
	return true;
}

static struct tile_setting *
setting_find(struct wl_list *list, const char *key)
{
	struct tile_setting *setting;
	wl_list_for_each(setting, list, link) {
		if (!strcmp(setting->key, key)) {
			return setting;
		}
	}
	return NULL;
}

static void
setting_put(struct wl_list *list, const char *key, enum tile_kind kind)
{
	struct tile_setting *setting = setting_find(list, key);
	if (!setting) {
		setting = znew(*setting);
		setting->key = xstrdup(key);
		wl_list_insert(list->prev, &setting->link);
	}
	setting->kind = kind;
}

static void
settings_clear(struct wl_list *list)
{
	struct tile_setting *setting, *tmp;
	wl_list_for_each_safe(setting, tmp, list, link) {
		wl_list_remove(&setting->link);
		free(setting->key);
		free(setting);
	}
}

static void
desktop_key(char *key, size_t size, struct workspace *workspace,
		struct output *output)
{
	snprintf(key, size, "%s/%d", output->wlr_output->name,
		workspace_number(workspace));
}

static enum tile_kind
tiling_kind(struct workspace *workspace, struct output *output)
{
	if (!tiling.ready || wl_list_empty(&tiling.settings) || !output) {
		return TILE_OFF;
	}
	char key[256];
	struct tile_setting *setting = NULL;
	if (server.workspaces.per_output) {
		desktop_key(key, sizeof(key), workspace, output);
		setting = setting_find(&tiling.settings, key);
	}
	if (!setting) {
		snprintf(key, sizeof(key), "%d", workspace_number(workspace));
		setting = setting_find(&tiling.settings, key);
	}
	return setting ? setting->kind : TILE_OFF;
}

/* ------------------------------------------------------------- tiling.conf */

static bool
config_path(char *path, size_t size, const char *suffix)
{
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	int n = xdg && *xdg
		? snprintf(path, size, "%s/hearth/%s", xdg, suffix)
		: snprintf(path, size, "%s/.config/hearth/%s", home ? home : "", suffix);
	return n > 0 && (size_t)n < size;
}

/* "key = value" in place; false for a comment or anything else */
static bool
split_line(char *line, char **key, char **value)
{
	line += strspn(line, " \t");
	char *equals = strchr(line, '=');
	if (*line == '#' || !equals || equals == line) {
		return false;
	}
	char *end = equals;
	while (end > line && (end[-1] == ' ' || end[-1] == '\t')) {
		end--;
	}
	*end = '\0';
	*key = line;
	*value = equals + 1 + strspn(equals + 1, " \t");
	(*value)[strcspn(*value, " \t\r\n")] = '\0';
	return true;
}

/* False when the file is there but can't be read: what's known stays */
static bool
settings_load(void)
{
	char path[4096];
	if (!config_path(path, sizeof(path), "tiling.conf")) {
		return false;
	}
	FILE *f = fopen(path, "r");
	if (!f && errno != ENOENT) {
		wlr_log_errno(WLR_ERROR, "firebox: can't read %s", path);
		return false;
	}
	enum tile_kind usual = tiling.usual;
	settings_clear(&tiling.settings);
	tiling.usual = TILE_MAIN;
	if (!f) {
		return true;
	}
	char line[512], *key, *value;
	while (fgets(line, sizeof(line), f)) {
		enum tile_kind kind;
		if (!split_line(line, &key, &value) || !kind_parse(value, &kind)) {
			continue;
		}
		if (!strcmp(key, "layout")) {
			if (kind != TILE_OFF) {
				tiling.usual = kind;
			}
		} else {
			setting_put(&tiling.settings, key, kind);
		}
	}
	fclose(f);
	/* Not written yet: still what was asked for */
	if (tiling.usual_unsaved) {
		tiling.usual = usual;
	}
	struct tile_setting *setting;
	wl_list_for_each(setting, &tiling.unsaved, link) {
		setting_put(&tiling.settings, setting->key, setting->kind);
	}
	return true;
}

/*
 * Writes the changes into the file as it is now (Settings writes it too, under
 * the same lock: hearth_settings_io.py), every other line kept, the last one
 * as tiling.conf.bak. False: somebody else has it, or it can't be written.
 */
static bool
settings_write(void)
{
	char path[4096], other[4096], bak[4096], lock[4096];
	if (!config_path(path, sizeof(path), "tiling.conf")
			|| !config_path(other, sizeof(other), ".tiling.conf.tmp")
			|| !config_path(bak, sizeof(bak), "tiling.conf.bak")
			|| !config_path(lock, sizeof(lock), ".tiling.conf.lock")) {
		return false;
	}
	char folder[4096];
	if (config_path(folder, sizeof(folder), "")) {
		mkdir(folder, 0755);
	}
	int fd = open(lock, O_RDWR | O_CREAT | O_CLOEXEC, 0600);
	if (fd < 0) {
		return false;
	}
	/* Never wait: the desktop would stand still */
	if (flock(fd, LOCK_EX | LOCK_NB) < 0) {
		close(fd);
		return false;
	}

	bool ok = false;
	FILE *from = fopen(path, "r");
	bool readable = from || errno == ENOENT;
	FILE *to = readable ? fopen(other, "w") : NULL;
	if (to) {
		if (!from) {
			fputs("# Which desktops arrange their windows by themselves"
				" (Settings > Windows & desktops)\n", to);
		}
		char line[512], copy[512], *key, *value;
		while (from && fgets(line, sizeof(line), from)) {
			memcpy(copy, line, sizeof(copy));
			if (split_line(copy, &key, &value)
					&& (setting_find(&tiling.unsaved, key)
					|| (tiling.usual_unsaved
						&& !strcmp(key, "layout")))) {
				continue;
			}
			fputs(line, to);
		}
		if (tiling.usual_unsaved) {
			fprintf(to, "layout=%s\n", kind_name(tiling.usual));
		}
		struct tile_setting *setting;
		wl_list_for_each(setting, &tiling.unsaved, link) {
			fprintf(to, "%s=%s\n", setting->key,
				kind_name(setting->kind));
		}
		ok = !ferror(to);
		ok = fclose(to) == 0 && ok;
	}
	if (from) {
		fclose(from);
	}
	if (ok) {
		unlink(bak);
		if (link(path, bak) < 0 && errno != ENOENT) {
			wlr_log_errno(WLR_DEBUG, "firebox: no %s", bak);
		}
		ok = rename(other, path) == 0;
	}
	if (!ok) {
		wlr_log_errno(WLR_ERROR, "firebox: can't write %s", path);
	}
	close(fd);   /* and the lock with it */
	return ok;
}

static int
handle_save_timer(void *data)
{
	if (settings_write()) {
		settings_clear(&tiling.unsaved);
		tiling.usual_unsaved = false;
		return 0;
	}
	if (++tiling.save_tries < SAVE_TRIES) {
		wl_event_source_timer_update(tiling.save_timer, SAVE_AGAIN_MS);
	} else {
		wlr_log(WLR_ERROR, "firebox: which desktops tile couldn't be saved");
	}
	return 0;
}

static void
settings_save(void)
{
	tiling.save_tries = 0;
	if (!tiling.save_timer) {
		tiling.save_timer = wl_event_loop_add_timer(
			server.wl_event_loop, handle_save_timer, NULL);
	}
	handle_save_timer(NULL);
}

/* ------------------------------------------------------- which windows tile */

static bool
is_type(struct view *view, enum lab_window_type type)
{
	return view->impl->contains_window_type
		&& view->impl->contains_window_type(view, type);
}

static bool
has_fixed_size(struct view *view)
{
#if HAVE_XWAYLAND
	if (view->type == LAB_XWAYLAND_VIEW) {
		struct xwayland_view *xwayland_view = (struct xwayland_view *)view;
		xcb_size_hints_t *hints =
			xwayland_view->xwayland_surface->size_hints;
		return hints && hints->max_width > 0 && hints->max_height > 0
			&& hints->min_width == hints->max_width
			&& hints->min_height == hints->max_height;
	}
#endif
	return false;   /* xdg-shell: those count as dialogs (xdg.c) */
}

/* A game, or a video that floats over the rest: they keep their own size */
static bool
floats_by_nature(struct view *view)
{
	return !strncasecmp(view->app_id, "steam_app_", 10)
		|| !strcasecmp(view->app_id, "gamescope")
		|| !strcasecmp(view->title, "Picture-in-Picture")
		|| !strcasecmp(view->title, "Picture in picture");
}

static bool
is_open(struct view *view)
{
	return view->mapped && !view->minimized && view->scene_tree
		&& view->workspace;
}

static bool
wants_tile(struct view *view)
{
	if (!is_open(view) || !view_is_focusable(view)
			|| view->tile.floating
			|| view->visible_on_all_workspaces
			|| view->layer != VIEW_LAYER_NORMAL
			|| (view->fullscreen && !view->tile.tiled)) {
		return false;
	}
	if (is_type(view, LAB_WINDOW_TYPE_DIALOG)
			|| is_type(view, LAB_WINDOW_TYPE_UTILITY)
			|| is_type(view, LAB_WINDOW_TYPE_SPLASH)
			|| is_type(view, LAB_WINDOW_TYPE_TOOLBAR)
			|| is_type(view, LAB_WINDOW_TYPE_MENU)
			|| is_type(view, LAB_WINDOW_TYPE_DOCK)
			|| is_type(view, LAB_WINDOW_TYPE_DESKTOP)
			|| is_type(view, LAB_WINDOW_TYPE_NOTIFICATION)
			|| view_is_modal_dialog(view)
			|| (view->impl->get_parent && view->impl->get_parent(view))
			|| has_fixed_size(view)
			|| view_has_strut_partial(view)) {
		return false;
	}
	return !floats_by_nature(view)
		&& window_rules_get_property(view, "fixedPosition") != LAB_PROP_TRUE;
}

static bool
is_moving(struct view *view)
{
	return server.input_mode == LAB_INPUT_STATE_MOVE
		&& server.grabbed_view == view;
}

static bool
in_tile(struct view *view, struct workspace *workspace, struct output *output)
{
	return view->tile.tiled && is_open(view) && view->workspace == workspace
		&& view->output == output;
}

/* ---------------------------------------------------------------- geometry */

static struct tile_box
outer_box(struct view *view)
{
	struct border margin = ssd_get_margin(view->ssd);
	return (struct tile_box){
		.x = view->pending.x - margin.left,
		.y = view->pending.y - margin.top,
		.width = view->pending.width + margin.left + margin.right,
		.height = view->pending.height + margin.top + margin.bottom,
	};
}

static struct tile_box
outer_min(struct view *view)
{
	struct view_size_hints hints = view_get_size_hints(view);
	struct border margin = ssd_get_margin(view->ssd);
	int width = MAX(hints.min_width, hints.base_width);
	int height = MAX(hints.min_height, hints.base_height);
	return (struct tile_box){
		.width = MAX(width, 1) + margin.left + margin.right,
		.height = MAX(height, 1) + margin.top + margin.bottom,
	};
}

static void
put_in_box(struct view *view, struct tile_box box)
{
	struct border margin = ssd_get_margin(view->ssd);
	struct wlr_box geo = {
		.x = box.x + margin.left,
		.y = box.y + margin.top,
		.width = MAX(box.width - margin.left - margin.right, 1),
		.height = MAX(box.height - margin.top - margin.bottom, 1),
	};
	if (wlr_box_equal(&geo, &view->pending)) {
		return;
	}
	/*
	 * Its own screen is away: remember that place (view->last_placement),
	 * so that it goes back there
	 */
	bool was = view->adjusting_for_layout_change;
	if (view->last_placement.output_name
			&& !output_from_name(view->last_placement.output_name)) {
		view->adjusting_for_layout_change = true;
	}
	view_move_resize(view, geo);
	view->adjusting_for_layout_change = was;
}

static struct tile_box
output_area(struct output *output, int gap)
{
	struct wlr_box usable = output_usable_area_in_layout_coords(output);
	return (struct tile_box){
		.x = usable.x + gap,
		.y = usable.y + gap,
		.width = MAX(usable.width - 2 * gap, 1),
		.height = MAX(usable.height - 2 * gap, 1),
	};
}

static void
part_store(struct view *view, struct tile_box box)
{
	struct tile_box area = output_area(view->output, 0);
	view->tile.part = (struct wlr_fbox){
		.x = (double)(box.x - area.x) / area.width,
		.y = (double)(box.y - area.y) / area.height,
		.width = (double)box.width / area.width,
		.height = (double)box.height / area.height,
	};
}

static struct tile_box
part_box(struct view *view)
{
	struct tile_box area = output_area(view->output, 0);
	struct wlr_fbox *part = &view->tile.part;
	int x1 = area.x + lround(part->x * area.width);
	int y1 = area.y + lround(part->y * area.height);
	int x2 = area.x + lround((part->x + part->width) * area.width);
	int y2 = area.y + lround((part->y + part->height) * area.height);
	return (struct tile_box){ x1, y1, MAX(x2 - x1, 1), MAX(y2 - y1, 1) };
}

bool
tiling_apply_geometry(struct view *view)
{
	if (view->tile.tiled) {
		if (view->tile.cell_output == view->output
				&& view->tile.cell.width > 0) {
			put_in_box(view, view->tile.cell);
		}
		tiling_schedule();
		return true;
	}
	if (view->tile.custom) {
		put_in_box(view, part_box(view));
		return true;
	}
	return false;
}

static void
notify_tiled(struct view *view)
{
	if (view->impl->notify_tiled) {
		view->impl->notify_tiled(view);
	}
}

/* ------------------------------------------------------------------- groups */

static int
compare_order(const void *a, const void *b)
{
	const struct view *va = *(struct view *const *)a;
	const struct view *vb = *(struct view *const *)b;
	if (va->tile.order != vb->tile.order) {
		return va->tile.order < vb->tile.order ? -1 : 1;
	}
	return va->creation_id < vb->creation_id ? -1 : 1;
}

static struct tile_widths *
widths_find(const char *key)
{
	struct tile_widths *widths;
	wl_list_for_each(widths, &tiling.widths, link) {
		if (!strcmp(widths->key, key)) {
			return widths;
		}
	}
	return NULL;
}

static const double *
group_widths(struct tile_group *group)
{
	int rows[TILE_MAX_COLUMNS];
	int columns = tile_columns(group->kind, group->count,
		MAX(group->area.width, group->area.height), rows);
	struct tile_widths *widths = widths_find(group->key);
	return widths && widths->kind == group->kind && widths->columns == columns
		? widths->weights : NULL;
}

static void
group_arrange(struct tile_group *group)
{
	tile_arrange(group->kind, group->area, rc.gap, group->count,
		group_widths(group), group->weights, group->mins, group->cells);
}

static void
group_free(struct tile_group *group)
{
	free(group->views);
	free(group->mins);
	free(group->weights);
	free(group->cells);
	*group = (struct tile_group){0};
}

/* The tiles of a desktop on a screen as they should be; false without any */
static bool
group_load(struct tile_group *group, struct workspace *workspace,
		struct output *output)
{
	*group = (struct tile_group){ .kind = tiling_kind(workspace, output) };
	if (group->kind == TILE_OFF || !output_is_usable(output)) {
		return false;
	}
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		group->count += in_tile(view, workspace, output);
	}
	if (!group->count) {
		return false;
	}
	group->views = znew_n(*group->views, group->count);
	group->mins = znew_n(*group->mins, group->count);
	group->weights = znew_n(*group->weights, group->count);
	group->cells = znew_n(*group->cells, group->count);
	int i = 0;
	wl_list_for_each(view, &server.views, link) {
		if (in_tile(view, workspace, output)) {
			group->views[i++] = view;
		}
	}
	qsort(group->views, group->count, sizeof(*group->views), compare_order);
	for (i = 0; i < group->count; i++) {
		group->mins[i] = outer_min(group->views[i]);
		group->weights[i] = group->views[i]->tile.weight;
	}
	group->area = output_area(output, rc.gap);
	desktop_key(group->key, sizeof(group->key), workspace, output);
	group_arrange(group);
	return true;
}

static void
group_apply(struct tile_group *group, struct output *output)
{
	for (int i = 0; i < group->count; i++) {
		struct view *view = group->views[i];
		view->tile.cell = group->cells[i];
		view->tile.cell_output = output;
		if (!view->fullscreen && view->maximized == VIEW_AXIS_NONE) {
			put_in_box(view, group->cells[i]);
		}
	}
}

static int
group_index(struct tile_group *group, struct view *view)
{
	for (int i = 0; i < group->count; i++) {
		if (group->views[i] == view) {
			return i;
		}
	}
	return -1;
}

/* ------------------------------------------------------ in and out of tiles */

static void
forget_snap(struct view *view)
{
	view->tiled = LAB_EDGE_NONE;
	view->tiled_region = NULL;
	zfree(view->tiled_region_evacuate);
	view->tile.custom = false;
}

static void
take_in(struct view *view)
{
	struct view_tile *tile = &view->tile;
	if (!tile->held) {
		/* Remember how it was, to put it back later */
		view_store_natural_geometry(view);
		tile->before.maximized = view->maximized;
		tile->before.edge = view->tiled;
		zfree(tile->before.region);
		if (view->tiled_region) {
			tile->before.region = xstrdup(view->tiled_region->name);
		} else if (view->tiled_region_evacuate) {
			tile->before.region = xstrdup(view->tiled_region_evacuate);
		}
	}
	view_set_shade(view, false);
	view_set_maximized(view, VIEW_AXIS_NONE);
	forget_snap(view);
	tile->tiled = true;
	tile->cell_output = NULL;
	if (tile->order == 0) {
		tile->order = ++tiling.next_order;
	}
	if (tile->weight <= 0) {
		tile->weight = 1;
	}
	notify_tiled(view);
}

/* back: also maximized or snapped again, when it was before */
static void
let_go(struct view *view, bool back)
{
	struct view_tile *tile = &view->tile;
	tile->tiled = false;
	tile->order = 0;
	tile->weight = 0;
	notify_tiled(view);
	if (view->fullscreen || view->maximized != VIEW_AXIS_NONE) {
		/* Its own size waits until it's done with that */
		return;
	}
	view_apply_natural_geometry(view);
	if (!back || !output_is_usable(view->output)) {
		return;
	}
	struct region *region = tile->before.region
		? regions_from_name(tile->before.region, view->output) : NULL;
	if (tile->before.maximized != VIEW_AXIS_NONE) {
		view_maximize(view, tile->before.maximized);
	} else if (tile->before.edge != LAB_EDGE_NONE) {
		view_snap_to_edge(view, tile->before.edge,
			/*across_outputs*/ false, /*combine*/ false);
	} else if (region) {
		view_snap_to_region(view, region);
	}
}

static void
arrange(void)
{
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (!view->scene_tree || !view->workspace || is_moving(view)
				|| !output_is_usable(view->output)) {
			continue;
		}
		bool on = tiling_kind(view->workspace, view->output) != TILE_OFF;
		if (view->tile.tiled) {
			if (!on) {
				let_go(view, /*back*/ true);
			} else if (is_open(view) && !wants_tile(view)) {
				let_go(view, /*back*/ false);
			}
		} else if (on && wants_tile(view)) {
			take_in(view);
		}
		view->tile.held = false;
	}

	struct view *moving = server.input_mode == LAB_INPUT_STATE_MOVE
		? server.grabbed_view : NULL;
	struct workspace *workspace;
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		struct output *output;
		wl_list_for_each(output, &server.outputs, link) {
			if (workspace->set->output && workspace->set->output != output) {
				continue;
			}
			if (moving && moving->tile.held
					&& moving->tile.from == workspace
					&& moving->tile.from_output == output) {
				/* Its place waits until it's dropped */
				continue;
			}
			struct tile_group group;
			if (group_load(&group, workspace, output)) {
				/* The order as small numbers again */
				for (int i = 0; i < group.count; i++) {
					group.views[i]->tile.order = i + 1;
				}
				if (tiling.next_order < group.count) {
					tiling.next_order = group.count;
				}
				group_apply(&group, output);
			}
			group_free(&group);
		}
	}
	tiling.settle = false;
	cursor_update_focus();
}

static void
handle_idle(void *data)
{
	tiling.idle = NULL;
	if (drag.active) {
		return;   /* interactive_cancel() asks again */
	}
	arrange();
}

void
tiling_schedule(void)
{
	if (!tiling.ready || tiling.idle) {
		return;
	}
	bool any = tiling.settle;
	struct tile_setting *setting;
	wl_list_for_each(setting, &tiling.settings, link) {
		any |= setting->kind != TILE_OFF;
	}
	if (any) {
		tiling.idle = wl_event_loop_add_idle(
			server.wl_event_loop, handle_idle, NULL);
	}
}

/* ----------------------------------------------------- hooks from view.c */

void
tiling_view_untiled(struct view *view)
{
	view->tile.custom = false;
	if (!view->tile.tiled) {
		return;
	}
	view->tile.tiled = false;
	if (is_moving(view)) {
		view->tile.held = true;
		view->tile.from = view->workspace;
		view->tile.from_output = view->output;
	} else {
		/* Snapped, moved or resized by a shortcut or a menu */
		view->tile.floating = true;
	}
	tiling_schedule();
}

void
tiling_view_raised(struct view *view)
{
	if (!view->tile.tiled || view->fullscreen
			|| view->maximized != VIEW_AXIS_NONE) {
		return;
	}
	struct view *other;
	wl_list_for_each_reverse(other, &server.views, link) {
		if (other->workspace == view->workspace && other->scene_tree
				&& other->output == view->output
				&& other->layer == VIEW_LAYER_NORMAL
				&& view_is_floating(other)) {
			wlr_scene_node_raise_to_top(&other->scene_tree->node);
		}
	}
}

void
tiling_view_destroy(struct view *view)
{
	zfree(view->tile.before.region);
	view->tile.tiled = false;
	for (int i = 0; drag.active && i < drag.count; i++) {
		if (drag.views[i] == view) {
			tiling_resize_end();
		}
	}
}

/* --------------------------------------------------------- dropping a window */

/* The desktop and screen under the pointer, when that one tiles */
static bool
drop_place(struct workspace **workspace, struct output **output)
{
	*output = output_nearest_to_cursor();
	if (!output_is_usable(*output)) {
		return false;
	}
	*workspace = workspaces_for_output(*output);
	return tiling_kind(*workspace, *output) != TILE_OFF;
}

bool
tiling_can_drop(struct view *view)
{
	struct workspace *workspace;
	struct output *output;
	return view && is_moving(view) && drop_place(&workspace, &output)
		&& wants_tile(view);
}

struct view *
tiling_drop_target(struct view *view, struct wlr_box *box)
{
	struct workspace *workspace;
	struct output *output;
	if (!view || !is_moving(view) || !drop_place(&workspace, &output)
			|| !wants_tile(view)) {
		return NULL;
	}
	int x = server.seat.cursor->x, y = server.seat.cursor->y;
	struct tile_box own = view->tile.cell;
	if (view->tile.held && view->tile.from == workspace
			&& view->tile.from_output == output
			&& x >= own.x && x < own.x + own.width
			&& y >= own.y && y < own.y + own.height) {
		return NULL;   /* back where it was */
	}
	struct view *found = NULL, *other;
	wl_list_for_each(other, &server.views, link) {
		if (other == view || !in_tile(other, workspace, output)) {
			continue;
		}
		struct tile_box *cell = &other->tile.cell;
		if (x >= cell->x - rc.gap && x < cell->x + cell->width + rc.gap
				&& y >= cell->y - rc.gap
				&& y < cell->y + cell->height + rc.gap) {
			found = other;
			*box = (struct wlr_box){
				cell->x, cell->y, cell->width, cell->height,
			};
		}
	}
	return found;
}

bool
tiling_drop(struct view *view)
{
	struct workspace *workspace;
	struct output *output;
	if (!is_moving(view) || !drop_place(&workspace, &output)
			|| !wants_tile(view) || view->tile.tiled) {
		return false;
	}
	struct wlr_box box;
	struct view *target = tiling_drop_target(view, &box);
	bool same = view->tile.held && view->tile.from == workspace
		&& view->tile.from_output == output;
	if (view->output != output) {
		view_set_output(view, output);
	}
	if (target && same) {
		/* They trade places */
		double order = view->tile.order, weight = view->tile.weight;
		view->tile.order = target->tile.order;
		view->tile.weight = target->tile.weight;
		target->tile.order = order;
		target->tile.weight = weight;
	} else if (!same) {
		/* From another desktop or screen: next to the one it's dropped on */
		view->tile.weight = 1;
		view->tile.order = target ? target->tile.order - 0.5 : 0;
		if (target && server.seat.cursor->y > box.y + box.height / 2) {
			view->tile.order += 1;
		}
	}
	tiling_schedule();
	return true;
}

/* -------------------------------------------------------- dragging an edge */

static enum tile_edge
edge_of(enum lab_edge edge)
{
	return edge & LAB_EDGE_LEFT ? TILE_LEFT : edge & LAB_EDGE_RIGHT
		? TILE_RIGHT : edge & LAB_EDGE_TOP ? TILE_TOP : TILE_BOTTOM;
}

static bool
is_snapped(struct view *view)
{
	return is_open(view) && !view->tile.tiled && !view->fullscreen
		&& view->maximized == VIEW_AXIS_NONE && !view->shaded
		&& (view->tile.custom || view->tiled_region
			|| (view->tiled && view->tiled != LAB_EDGE_CENTER));
}

void
tiling_resize_end(void)
{
	drag.active = false;
	zfree(drag.views);
	zfree(drag.boxes);
	zfree(drag.mins);
	zfree(drag.side_x);
	zfree(drag.side_y);
	drag.count = 0;
}

static bool
snapped_resize_begin(struct view *view, enum lab_edge edges)
{
	int count = 0;
	struct view *other;
	wl_list_for_each(other, &server.views, link) {
		count += is_snapped(other) && other->workspace == view->workspace
			&& other->output == view->output;
	}
	drag.views = znew_n(*drag.views, count);
	drag.boxes = znew_n(*drag.boxes, count);
	drag.mins = znew_n(*drag.mins, count);
	drag.side_x = znew_n(*drag.side_x, count);
	drag.side_y = znew_n(*drag.side_y, count);
	wl_list_for_each(other, &server.views, link) {
		if (is_snapped(other) && other->workspace == view->workspace
				&& other->output == view->output) {
			if (other == view) {
				drag.index = drag.count;
			}
			drag.views[drag.count] = other;
			drag.boxes[drag.count] = outer_box(other);
			drag.mins[drag.count++] = outer_min(other);
		}
	}

	int found = 0;
	if (edges & LAB_EDGES_LEFT_RIGHT) {
		found += tile_line_members(drag.boxes, count, drag.index,
			edge_of(edges & LAB_EDGES_LEFT_RIGHT),
			rc.gap, LINE_SLOP, drag.side_x);
	}
	if (edges & LAB_EDGES_TOP_BOTTOM) {
		found += tile_line_members(drag.boxes, count, drag.index,
			edge_of(edges & LAB_EDGES_TOP_BOTTOM),
			rc.gap, LINE_SLOP, drag.side_y);
	}
	if (!found) {
		tiling_resize_end();
		return false;   /* on its own: resized as any window */
	}
	for (int i = 0; i < count; i++) {
		if (drag.side_x[i] || drag.side_y[i]) {
			other = drag.views[i];
			forget_snap(other);
			other->tile.custom = true;
			part_store(other, drag.boxes[i]);
			notify_tiled(other);
		}
	}
	drag.snapped = true;
	return true;
}

bool
tiling_resize_begin(struct view *view, enum lab_edge edges)
{
	tiling_resize_end();
	if (!output_is_usable(view->output)) {
		return false;
	}
	drag.edges = edges;
	drag.workspace = view->workspace;
	drag.output = view->output;

	if (is_snapped(view)) {
		drag.active = snapped_resize_begin(view, edges);
		return drag.active;
	}
	if (!view->tile.tiled) {
		return false;
	}

	view_set_maximized(view, VIEW_AXIS_NONE);
	struct tile_group group;
	if (!group_load(&group, view->workspace, view->output)) {
		group_free(&group);
		return false;
	}
	drag.snapped = false;
	drag.count = group.count;
	drag.index = group_index(&group, view);
	drag.views = group.views;
	drag.boxes = group.cells;
	drag.mins = group.mins;
	group.views = NULL;
	group.cells = group.mins = NULL;
	group_free(&group);
	drag.active = drag.index >= 0;
	return drag.active;
}

/* An edge of a tile moved by dx, dy from where drag.boxes (cells) has it */
static bool
move_tile_edges(struct tile_group *group, const struct tile_box *cells,
		int index, enum lab_edge edges, int dx, int dy)
{
	double columns[TILE_MAX_COLUMNS] = {0};
	bool upright = group->area.height > group->area.width;
	bool moved = false;
	enum lab_edge pair[2] = {
		edges & LAB_EDGES_LEFT_RIGHT, edges & LAB_EDGES_TOP_BOTTOM,
	};
	for (int i = 0; i < 2; i++) {
		if (!pair[i] || !tile_drag_edge(group->kind, group->area, rc.gap,
				group->count, cells, group->mins, index,
				edge_of(pair[i]), i ? dy : dx,
				columns, group->weights)) {
			continue;
		}
		moved = true;
		if ((i == 0) == upright) {
			continue;   /* within a column: in group->weights */
		}
		struct tile_widths *widths = widths_find(group->key);
		if (!widths) {
			widths = znew(*widths);
			widths->key = xstrdup(group->key);
			wl_list_insert(&tiling.widths, &widths->link);
		}
		int rows[TILE_MAX_COLUMNS];
		widths->kind = group->kind;
		widths->columns = tile_columns(group->kind, group->count,
			MAX(group->area.width, group->area.height), rows);
		memcpy(widths->weights, columns, sizeof(widths->weights));
	}
	for (int i = 0; moved && i < group->count; i++) {
		group->views[i]->tile.weight = group->weights[i];
	}
	return moved;
}

bool
tiling_resize(double dx, double dy)
{
	struct view *view = server.grabbed_view;
	if (!drag.active) {
		/* A tile whose layout changed meanwhile: nothing until let go */
		return view && (view->tile.tiled || view->tile.custom);
	}

	if (drag.snapped) {
		enum lab_edge across = drag.edges & LAB_EDGES_LEFT_RIGHT;
		enum lab_edge along = drag.edges & LAB_EDGES_TOP_BOTTOM;
		int mx = across ? tile_line_clamp(drag.boxes, drag.mins, drag.side_x,
			drag.count, edge_of(across), lround(dx)) : 0;
		int my = along ? tile_line_clamp(drag.boxes, drag.mins, drag.side_y,
			drag.count, edge_of(along), lround(dy)) : 0;
		for (int i = 0; i < drag.count; i++) {
			if (!drag.side_x[i] && !drag.side_y[i]) {
				continue;
			}
			struct tile_box box = drag.boxes[i];
			if (drag.side_x[i] > 0) {
				box.x += mx;
			}
			box.width -= drag.side_x[i] * mx;
			if (drag.side_y[i] > 0) {
				box.y += my;
			}
			box.height -= drag.side_y[i] * my;
			part_store(drag.views[i], box);
			put_in_box(drag.views[i], box);
		}
		return true;
	}

	struct tile_group group;
	bool same = group_load(&group, drag.workspace, drag.output)
		&& group.count == drag.count;
	for (int i = 0; same && i < group.count; i++) {
		same = group.views[i] == drag.views[i];
	}
	if (!same) {
		tiling_resize_end();
	} else if (move_tile_edges(&group, drag.boxes, drag.index, drag.edges,
			lround(dx), lround(dy))) {
		group_arrange(&group);
		group_apply(&group, drag.output);
	}
	group_free(&group);
	return true;
}

/* ------------------------------------------------------------- the shortcuts */

/* Start over: every window there gets a tile, the one in use first */
static void
start_over(struct workspace *workspace, struct output *output)
{
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (view->workspace == workspace && !view->tile.tiled
				&& (!output || view->output == output)) {
			view->tile.floating = false;
			view->tile.order = 0;
		}
	}
}

static void
set_kind(enum tile_kind kind)
{
	struct output *output = output_nearest_to_cursor();
	if (!output) {
		return;
	}
	struct workspace *workspace = workspaces_for_output(output);
	char key[256];
	if (server.workspaces.per_output) {
		desktop_key(key, sizeof(key), workspace, output);
	} else {
		snprintf(key, sizeof(key), "%d", workspace_number(workspace));
	}
	if (tiling_kind(workspace, output) == TILE_OFF) {
		start_over(workspace,
			server.workspaces.per_output ? output : NULL);
	}
	if (kind != TILE_OFF && kind != tiling.usual) {
		tiling.usual = kind;
		tiling.usual_unsaved = true;
	}
	setting_put(&tiling.settings, key, kind);
	setting_put(&tiling.unsaved, key, kind);
	tiling.settle = true;
	tiling_schedule();
	settings_save();
	wlr_log(WLR_INFO, "firebox: tiling %s: %s", key, kind_name(kind));
}

void
tiling_toggle(void)
{
	struct output *output = output_nearest_to_cursor();
	if (output) {
		set_kind(tiling_kind(workspaces_for_output(output), output)
			== TILE_OFF ? tiling.usual : TILE_OFF);
	}
}

void
tiling_next_layout(void)
{
	struct output *output = output_nearest_to_cursor();
	if (!output) {
		return;
	}
	enum tile_kind kind = tiling_kind(workspaces_for_output(output), output);
	set_kind(kind == TILE_OFF ? tiling.usual
		: kind == TILE_MAIN ? TILE_EVEN : TILE_MAIN);
}

void
tiling_toggle_float(struct view *view)
{
	if (tiling_kind(view->workspace, view->output) == TILE_OFF) {
		return;
	}
	if (view->tile.tiled) {
		view->tile.floating = true;
		if (view->maximized != VIEW_AXIS_NONE && !view->fullscreen) {
			view_set_maximized(view, VIEW_AXIS_NONE);
		}
		let_go(view, /*back*/ false);
		view_move_to_front(view);
	} else {
		view->tile.floating = false;
	}
	tiling_schedule();
}

static bool
edge_from_direction(enum lab_edge direction, enum tile_edge *edge)
{
	if (!lab_edge_is_cardinal(direction)) {
		return false;
	}
	*edge = edge_of(direction);
	return true;
}

void
tiling_swap(struct view *view, enum lab_edge direction)
{
	enum tile_edge side;
	struct tile_group group;
	if (!view->tile.tiled || !edge_from_direction(direction, &side)) {
		return;
	}
	if (group_load(&group, view->workspace, view->output)) {
		int me = group_index(&group, view);
		int other = tile_neighbor(group.cells, group.count, me, side);
		if (me >= 0 && other >= 0) {
			struct view_tile *a = &view->tile;
			struct view_tile *b = &group.views[other]->tile;
			double order = a->order, weight = a->weight;
			a->order = b->order;
			a->weight = b->weight;
			b->order = order;
			b->weight = weight;
			tiling_schedule();
		}
	}
	group_free(&group);
}

void
tiling_nudge(struct view *view, enum lab_edge direction)
{
	enum tile_edge side;
	struct tile_group group;
	if (!view->tile.tiled || !edge_from_direction(direction, &side)) {
		return;
	}
	if (group_load(&group, view->workspace, view->output)) {
		int me = group_index(&group, view);
		bool back = side == TILE_LEFT || side == TILE_TOP;
		int dx = direction & LAB_EDGES_LEFT_RIGHT ? NUDGE : 0;
		int dy = direction & LAB_EDGES_TOP_BOTTOM ? NUDGE : 0;
		/*
		 * The line on the right (or below) moves that way; at the end
		 * of the screen it's the one on the left (or above)
		 */
		enum lab_edge edge = direction & LAB_EDGES_LEFT_RIGHT
			? LAB_EDGE_RIGHT : LAB_EDGE_BOTTOM;
		if (me >= 0 && (move_tile_edges(&group, group.cells, me, edge,
					back ? -dx : dx, back ? -dy : dy)
				|| move_tile_edges(&group, group.cells, me,
					lab_edge_invert(edge),
					back ? -dx : dx, back ? -dy : dy))) {
			tiling_schedule();
		}
	}
	group_free(&group);
}

/* ----------------------------------------------------------- start and stop */

void
tiling_init(void)
{
	wl_list_init(&tiling.settings);
	wl_list_init(&tiling.unsaved);
	wl_list_init(&tiling.widths);
	tiling.usual = TILE_MAIN;
	settings_load();
	tiling.ready = true;
}

/* Settings changed the file (or something else did: then nothing happens) */
void
tiling_reconfigure(void)
{
	if (!tiling.ready) {
		return;
	}
	struct {
		struct workspace *workspace;
		struct output *output;
	} *off;
	int count = 0, max = wl_list_length(&server.workspaces.all)
		* wl_list_length(&server.outputs);
	off = znew_n(*off, max ? max : 1);
	struct workspace *workspace;
	struct output *output;
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		wl_list_for_each(output, &server.outputs, link) {
			if (tiling_kind(workspace, output) == TILE_OFF) {
				off[count].workspace = workspace;
				off[count++].output = output;
			}
		}
	}
	if (settings_load()) {
		for (int i = 0; i < count; i++) {
			if (tiling_kind(off[i].workspace, off[i].output) != TILE_OFF) {
				start_over(off[i].workspace, off[i].output);
			}
		}
	}
	free(off);
	tiling.settle = true;
	tiling_schedule();
}

void
tiling_finish(void)
{
	tiling.ready = false;
	tiling_resize_end();
	if (tiling.idle) {
		wl_event_source_remove(tiling.idle);
		tiling.idle = NULL;
	}
	if (tiling.save_timer) {
		wl_event_source_remove(tiling.save_timer);
		tiling.save_timer = NULL;
	}
	settings_clear(&tiling.settings);
	settings_clear(&tiling.unsaved);
	struct tile_widths *widths, *tmp;
	wl_list_for_each_safe(widths, tmp, &tiling.widths, link) {
		wl_list_remove(&widths->link);
		free(widths->key);
		free(widths);
	}
}
