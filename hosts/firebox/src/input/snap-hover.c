// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's snap choices under Maximize: rest the pointer on a window's
 * maximize button and Mantel shows its snap layouts right under it.
 *
 * Mantel asks for it by keeping $XDG_RUNTIME_DIR/hearth-snap-hover (the
 * Windows 11 style does). Without that file nothing is started, and there is
 * no timer unless the pointer is on a maximize button. Mantel is told with
 * its own hearth-mantel-ipc; nothing here waits for an answer.
 */
#define _POSIX_C_SOURCE 200809L
#include "input/snap-hover.h"
#include <glib.h>
#include <stdlib.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_output.h>
#include <scenefx/types/wlr_scene.h>
#include "common/spawn.h"
#include "config/rcxml.h"
#include "labwc.h"
#include "node.h"
#include "output.h"
#include "ssd-internal.h"
#include "theme.h"
#include "view.h"

#define REST_MS 450

static struct wl_event_source *timer;
static bool waiting;   /* the timer is running */
static bool told;      /* Mantel was told the pointer rests there */

static bool
wanted(void)
{
	const char *run = getenv("XDG_RUNTIME_DIR");
	if (!run || !*run) {
		return false;
	}
	gchar *path = g_build_filename(run, "hearth-snap-hover", NULL);
	bool there = access(path, F_OK) == 0;
	g_free(path);
	return there;
}

static int
rested(void *data)
{
	waiting = false;
	struct ssd_button *button = server.hovered_button;
	if (!button || button->type != LAB_NODE_BUTTON_MAXIMIZE
			|| server.input_mode != LAB_INPUT_STATE_PASSTHROUGH) {
		return 0;
	}
	struct view *view = node_view_from_node(button->node);
	if (!view || !output_is_usable(view->output) || !wanted()) {
		return 0;
	}
	int x = 0, y = 0;
	wlr_scene_node_coords(button->node, &x, &y);
	struct theme *theme = rc.theme;
	/* "t:" first, so a title is never taken for an option */
	gchar *id = g_strconcat("t:", view->app_id ? view->app_id : "", NULL);
	gchar *title = g_strconcat("t:", view->title ? view->title : "", NULL);
	gchar *qid = g_shell_quote(id);
	gchar *qtitle = g_shell_quote(title);
	gchar *cmd = g_strdup_printf(
		"hearth-mantel-ipc call snap restOpen %s %s %s %d %d %s",
		qid, qtitle, view->output->wlr_output->name,
		x + theme->window_button_width / 2,
		y + theme->window_button_height,
		view == server.active_view ? "front" : "behind");
	spawn_async_no_shell(cmd);
	told = true;
	g_free(cmd);
	g_free(qtitle);
	g_free(qid);
	g_free(title);
	g_free(id);
	return 0;
}

static void
stop(void)
{
	if (waiting) {
		wl_event_source_timer_update(timer, 0);
		waiting = false;
	}
}

static void
left(void)
{
	stop();
	if (told) {
		told = false;
		spawn_async_no_shell("hearth-mantel-ipc call snap hoverEnd");
	}
}

void
snap_hover_changed(struct ssd_button *button)
{
	left();
	if (!button || button->type != LAB_NODE_BUTTON_MAXIMIZE) {
		return;
	}
	if (!timer) {
		timer = wl_event_loop_add_timer(server.wl_event_loop, rested, NULL);
		if (!timer) {
			return;
		}
	}
	waiting = true;
	wl_event_source_timer_update(timer, REST_MS);
}

void
snap_hover_cancel(void)
{
	left();
}

void
snap_hover_finish(void)
{
	if (timer) {
		wl_event_source_remove(timer);
		timer = NULL;
	}
	waiting = false;
	told = false;
}
