/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef LABWC_WORKSPACES_H
#define LABWC_WORKSPACES_H

#include <stdbool.h>
#include <wayland-util.h>
#include <wayland-server-core.h>

struct output;
struct seat;
struct server;
struct view;
struct wlr_scene_tree;

/*
 * Firebox: a row of desktops. There is one for all screens, or one per screen
 * with <desktops><perOutput>yes</perOutput>; its desktops are the ones in
 * server.workspaces.all with this set.
 */
struct workspace_set {
	struct wl_list link; /* struct server.workspaces.sets */

	char *output_name;       /* NULL: every screen's */
	struct output *output;   /* NULL: every screen's, or its screen is away */
	struct workspace *current;
	struct workspace *last;
	struct wlr_ext_workspace_group_handle_v1 *ext_group;
};

struct workspace {
	struct wl_list link; /* struct server.workspaces */

	struct workspace_set *set;
	char *name;
	struct wlr_scene_tree *tree;
	struct wlr_scene_tree *view_trees[3];

	struct wlr_ext_workspace_handle_v1 *ext_workspace;
};

void workspaces_init(void);
void workspaces_switch_to(struct workspace *target, bool update_focus);
void workspaces_destroy(void);
void workspaces_osd_hide(struct seat *seat);
struct workspace *workspaces_find(struct workspace *anchor, const char *name,
	bool wrap);
void workspaces_reconfigure(void);

/* Firebox: is this the desktop its screen (or every screen) shows? */
bool workspace_is_shown(struct workspace *workspace);
/* Which desktop of its set, from 1 */
int workspace_number(struct workspace *workspace);
/* The desktop shown on that screen, and on the one the pointer is on */
struct workspace *workspaces_for_output(struct output *output);
struct workspace *workspaces_at_cursor(void);
/* Focus the topmost window of the desktop shown on that desktop's screen */
void workspaces_focus_topmost(struct workspace *workspace);

/* Screens come and go, and windows change screens */
void workspaces_output_added(struct output *output);
void workspaces_output_removed(struct output *output);
void workspaces_outputs_arranged(void);
void workspaces_view_output_changed(struct view *view);

#endif /* LABWC_WORKSPACES_H */
