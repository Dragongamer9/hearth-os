/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_TILING_LAYOUT_H
#define FIREBOX_TILING_LAYOUT_H

#include <stdbool.h>

/*
 * Firebox: the arithmetic of automatic tiling and of resizing snapped windows
 * together (tiling.c uses it). Nothing here knows about windows, so
 * t/tiling-layout.c can check it alone.
 *
 * A layout is a few columns next to each other, each with its windows under
 * one another. On an upright screen the same thing is turned: rows, each with
 * its windows side by side.
 */

struct tile_box {
	int x, y, width, height;
};

enum tile_kind {
	TILE_OFF = 0,
	TILE_MAIN,      /* one big window, the others stacked beside it */
	TILE_EVEN,      /* everyone the same size */
};

enum tile_edge {
	TILE_LEFT,
	TILE_RIGHT,
	TILE_TOP,
	TILE_BOTTOM,
};

#define TILE_MAX_COLUMNS 16

/* No window is made smaller than this by dragging an edge */
#define TILE_MIN_SIZE 120

/*
 * How many windows go in each column (rows[]); returns how many columns.
 * major: the long side of the area.
 */
int tile_columns(enum tile_kind kind, int count, int major,
	int rows[TILE_MAX_COLUMNS]);

/*
 * Splits total into n parts with gap between them, by weight (<= 0 counts as
 * 1). A part isn't smaller than its mins[] (NULL: none) as long as all of them
 * fit. The parts and gaps add up to exactly total.
 */
void tile_split(int total, int gap, int n, const double *weights,
	const int *mins, int *pos, int *size);

/*
 * The cells of count windows in area. col_weights: one per column (0: the
 * layout's own), row_weights: one per window, mins: the smallest width and
 * height of each window (NULL: none).
 */
void tile_arrange(enum tile_kind kind, struct tile_box area, int gap,
	int count, const double *col_weights, const double *row_weights,
	const struct tile_box *mins, struct tile_box *cells);

/*
 * The weights after an edge of window index was dragged by delta from where it
 * was in cells (what tile_arrange() gave). False when that edge is at the end
 * of the screen, where there is nobody to share with.
 */
bool tile_drag_edge(enum tile_kind kind, struct tile_box area, int gap,
	int count, const struct tile_box *cells, const struct tile_box *mins,
	int index, enum tile_edge edge, int delta,
	double *col_weights, double *row_weights);

/* The cell at a point, or the nearest one; -1 without cells */
int tile_at(const struct tile_box *cells, int count, int x, int y);

/* The cell next to index on that side, the one it shares most with, or -1 */
int tile_neighbor(const struct tile_box *cells, int count, int index,
	enum tile_edge side);

/*
 * Snapped windows that share the edge being dragged: side[i] is -1 for one
 * that ends at that line, 1 for one that starts there and 0 for the others.
 * Returns how many there are besides the grabbed one.
 */
int tile_line_members(const struct tile_box *boxes, int count, int grabbed,
	enum tile_edge edge, int gap, int slop, signed char *side);

/* How far that line can really move, with everyone still at least mins[] */
int tile_line_clamp(const struct tile_box *boxes, const struct tile_box *mins,
	const signed char *side, int count, enum tile_edge edge, int delta);

#endif /* FIREBOX_TILING_LAYOUT_H */
