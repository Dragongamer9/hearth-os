/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_TILING_H
#define FIREBOX_TILING_H

#include <stdbool.h>
#include <wlr/util/box.h>
#include "common/edge.h"
#include "tiling-layout.h"

struct output;
struct view;
struct workspace;

/*
 * Firebox: automatic tiling, per desktop (and per screen when each screen has
 * its own desktops), off until someone turns it on. A window with a tile is a
 * tiled view like a snapped one: its own size and place wait in
 * view->natural_geometry, and view_set_untiled() takes it out.
 *
 * Which desktops tile is kept in ~/.config/hearth/tiling.conf, written here
 * (the shortcuts) and by Hearth Settings:
 *   layout=main        what the shortcut turns on: main or even
 *   2=even             desktop 2, on every screen
 *   HDMI-A-1/2=off     desktop 2 of that screen, when screens have their own
 */
struct view_tile {
	bool tiled;             /* it has a tile */
	bool custom;            /* snapped, then resized with its neighbors */
	bool floating;          /* taken out of the tiles by hand */
	bool held;              /* dragged out of its tile, not dropped yet */
	double order;           /* 0: not placed yet */
	double weight;          /* its share of its column */
	struct tile_box cell;   /* the tile, window frame included */
	struct output *cell_output;
	struct workspace *from; /* where it was picked up, only to compare */
	struct output *from_output;
	struct wlr_fbox part;   /* custom: its share of the usable area */
	struct {                /* how it was before it got a tile */
		int maximized;  /* enum view_axis */
		enum lab_edge edge;
		char *region;
	} before;
};

void tiling_init(void);
void tiling_reconfigure(void);
void tiling_finish(void);

/* Something changed: put the tiles right once this event is handled */
void tiling_schedule(void);

/* view_set_untiled() */
void tiling_view_untiled(struct view *view);
/* Its place as a tile or as a resized snapped window; false when it's neither */
bool tiling_apply_geometry(struct view *view);
/* A tile came to the front: windows that float stay in front of it */
void tiling_view_raised(struct view *view);
void tiling_view_destroy(struct view *view);

/* Dragging a window: would it get a tile here, which one, and drop it */
bool tiling_can_drop(struct view *view);
struct view *tiling_drop_target(struct view *view, struct wlr_box *box);
bool tiling_drop(struct view *view);

/*
 * Dragging an edge of a tile, or of a snapped window that shares it with
 * another. begin says whether tiling handles this one.
 */
bool tiling_resize_begin(struct view *view, enum lab_edge edges);
bool tiling_resize(double dx, double dy);
void tiling_resize_end(void);

/* The shortcuts */
void tiling_toggle(void);
void tiling_next_layout(void);
void tiling_toggle_float(struct view *view);
void tiling_swap(struct view *view, enum lab_edge direction);
void tiling_nudge(struct view *view, enum lab_edge direction);

#endif /* FIREBOX_TILING_H */
