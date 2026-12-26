/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox (Hearth's compositor, based on labwc): window animations.
 *
 * Open, close, minimize, restore, maximize, snap and the slide between desktops. What moves is a picture of the window
 * (a "ghost": the same buffers, borders and blur, drawn moved, scaled and faded); the window itself is at its real
 * place and size from the first moment, unseen while its ghost moves, so a click, a key or focus never waits.
 * Driven by the outputs' own frames: frames are asked for only while something moves, none at rest.
 *
 * Settings: ~/.config/hearth/firebox.conf (Mantel writes it), read again on --reconfigure:
 *   animations=off|slow|normal|fast      (default normal)
 *   reduce_motion=0|1                    (1 = as off)
 */
#ifndef FIREBOX_MOTION_H
#define FIREBOX_MOTION_H

#include <stdbool.h>
#include <wlr/util/box.h>

struct motion;
struct output;
struct view;
struct workspace;
struct wlr_scene_node;
struct wlr_surface;

void motion_init(void);
void motion_reconfigure(void);
/* No animation from here on (Firebox is closing) */
void motion_finish(void);

/* On each output frame, before it is drawn */
void motion_frame(struct output *output);

/* The window was just shown (opened or brought back), or is about to be hidden (closed or minimized) */
void motion_view_shown(struct view *view);
void motion_view_hiding(struct view *view);
/* The window is about to get another place or size, in one step (maximize, snap, ...): it glides there */
void motion_view_glide(struct view *view);
/* The window's animation ends now, at its end state */
void motion_view_end(struct view *view);
/* The view is going away */
void motion_view_destroy(struct view *view);
void motion_end_all(void);

/* Around a switch of desktops: before anything is hidden, and after the new desktop is shown */
void motion_switch_begin(struct workspace *from, struct workspace *to);
void motion_switch_end(struct workspace *to);

/* Where the window's button is on the bar (foreign-toplevel's rectangle), relative to the bar's surface */
void motion_set_icon_box(struct view *view, struct wlr_surface *bar, struct wlr_box box);

/* wlr_scene_node_at() on the whole scene, with the real windows' frames there while their ghosts move */
struct wlr_scene_node *motion_node_at(double lx, double ly, double *sx, double *sy);

#endif /* FIREBOX_MOTION_H */
