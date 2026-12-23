// SPDX-License-Identifier: GPL-2.0-only
/* Firebox: the arithmetic of automatic tiling (see tiling-layout.h) */
#include "tiling-layout.h"
#include <stdlib.h>
#include <string.h>

/* Three windows side by side need at least this much each */
#define EVEN_COLUMN_MIN 480

/* The big window's share of the screen, before anyone drags its edge */
#define MAIN_SHARE 0.6

int
tile_columns(enum tile_kind kind, int count, int major,
		int rows[TILE_MAX_COLUMNS])
{
	memset(rows, 0, TILE_MAX_COLUMNS * sizeof(rows[0]));
	if (count <= 0 || kind == TILE_OFF) {
		return 0;
	}
	if (count == 1) {
		rows[0] = 1;
		return 1;
	}
	if (kind == TILE_MAIN) {
		rows[0] = 1;
		rows[1] = count - 1;
		return 2;
	}

	int cols = 1;
	while (cols * cols < count && cols < TILE_MAX_COLUMNS) {
		cols++;
	}
	if (count == 3 && major >= 3 * EVEN_COLUMN_MIN) {
		cols = 3;
	}
	/* What's left over goes in the last columns */
	int base = count / cols;
	int extra = count % cols;
	for (int i = 0; i < cols; i++) {
		rows[i] = base + (i >= cols - extra ? 1 : 0);
	}
	return cols;
}

static double
weight_of(const double *weights, int i)
{
	return weights && weights[i] > 0 ? weights[i] : 1.0;
}

void
tile_split(int total, int gap, int n, const double *weights,
		const int *mins, int *pos, int *size)
{
	if (n <= 0) {
		return;
	}
	int avail = total - gap * (n - 1);
	if (avail < n) {
		avail = n;
	}

	double *share = calloc(n, sizeof(*share));
	bool *fixed = calloc(n, sizeof(*fixed));
	if (!share || !fixed) {
		abort();
	}

	long wanted = 0;
	for (int i = 0; mins && i < n; i++) {
		wanted += mins[i] > 0 ? mins[i] : 0;
	}
	bool use_mins = mins && wanted <= avail;

	bool again = true;
	while (again) {
		again = false;
		double left = avail, sum = 0;
		for (int i = 0; i < n; i++) {
			if (fixed[i]) {
				left -= share[i];
			} else {
				sum += weight_of(weights, i);
			}
		}
		for (int i = 0; i < n; i++) {
			if (!fixed[i]) {
				share[i] = left * weight_of(weights, i) / sum;
			}
		}
		for (int i = 0; use_mins && i < n; i++) {
			if (!fixed[i] && share[i] < mins[i]) {
				share[i] = mins[i];
				fixed[i] = true;
				again = true;
			}
		}
	}

	/* Round the edges, not the sizes, so that nothing is left over */
	double end = 0;
	int before = 0;
	for (int i = 0; i < n; i++) {
		end += share[i];
		int edge = i == n - 1 ? avail : (int)(end + 0.5);
		pos[i] = before + i * gap;
		size[i] = edge - before;
		before = edge;
	}
	free(share);
	free(fixed);
}

static struct tile_box
turned(struct tile_box box)
{
	return (struct tile_box){
		.x = box.y, .y = box.x,
		.width = box.height, .height = box.width,
	};
}

static bool
is_upright(struct tile_box area)
{
	return area.height > area.width;
}

void
tile_arrange(enum tile_kind kind, struct tile_box area, int gap,
		int count, const double *col_weights, const double *row_weights,
		const struct tile_box *mins, struct tile_box *cells)
{
	bool upright = is_upright(area);
	if (upright) {
		area = turned(area);
	}
	int rows[TILE_MAX_COLUMNS];
	int cols = tile_columns(kind, count, area.width, rows);
	if (!cols) {
		return;
	}

	double weights[TILE_MAX_COLUMNS];
	int col_min[TILE_MAX_COLUMNS] = {0};
	int col_pos[TILE_MAX_COLUMNS], col_size[TILE_MAX_COLUMNS];
	for (int c = 0; c < cols; c++) {
		weights[c] = col_weights ? col_weights[c] : 0;
	}
	if (kind == TILE_MAIN && cols == 2
			&& (weights[0] <= 0 || weights[1] <= 0)) {
		weights[0] = MAIN_SHARE;
		weights[1] = 1 - MAIN_SHARE;
	}

	int *row_min = calloc(count, sizeof(*row_min));
	int *pos = calloc(count, sizeof(*pos));
	int *size = calloc(count, sizeof(*size));
	if (!row_min || !pos || !size) {
		abort();
	}
	for (int c = 0, i = 0; c < cols; c++) {
		for (int r = 0; r < rows[c]; r++, i++) {
			struct tile_box min = {0};
			if (mins) {
				min = upright ? turned(mins[i]) : mins[i];
			}
			row_min[i] = min.height;
			if (min.width > col_min[c]) {
				col_min[c] = min.width;
			}
		}
	}

	tile_split(area.width, gap, cols, weights, col_min, col_pos, col_size);
	for (int c = 0, first = 0; c < cols; first += rows[c], c++) {
		tile_split(area.height, gap, rows[c],
			row_weights ? row_weights + first : NULL,
			row_min + first, pos + first, size + first);
		for (int i = first; i < first + rows[c]; i++) {
			struct tile_box cell = {
				.x = area.x + col_pos[c],
				.y = area.y + pos[i],
				.width = col_size[c],
				.height = size[i],
			};
			cells[i] = upright ? turned(cell) : cell;
		}
	}
	free(row_min);
	free(pos);
	free(size);
}

static int
smallest(int min)
{
	return min > TILE_MIN_SIZE ? min : TILE_MIN_SIZE;
}

/* Moves the line between two neighbors, keeping both at least their minimum */
static void
move_line(double *a, double *b, int min_a, int min_b, int delta)
{
	if (*a + delta < min_a) {
		delta = min_a - *a;
	}
	if (*b - delta < min_b) {
		delta = *b - min_b;
	}
	if (*a + delta < min_a) {
		return;   /* no room for either */
	}
	*a += delta;
	*b -= delta;
}

bool
tile_drag_edge(enum tile_kind kind, struct tile_box area, int gap,
		int count, const struct tile_box *cells,
		const struct tile_box *mins, int index, enum tile_edge edge,
		int delta, double *col_weights, double *row_weights)
{
	(void)gap;
	bool upright = is_upright(area);
	int rows[TILE_MAX_COLUMNS];
	int cols = tile_columns(kind, count,
		upright ? area.height : area.width, rows);
	if (index < 0 || index >= count) {
		return false;
	}
	bool sideways = edge == TILE_LEFT || edge == TILE_RIGHT;
	bool first_edge = edge == TILE_LEFT || edge == TILE_TOP;

	int col = 0, first = 0;
	while (col < cols - 1 && index >= first + rows[col]) {
		first += rows[col++];
	}

	if (sideways != upright) {
		/* Between two columns */
		int a = first_edge ? col - 1 : col;
		if (a < 0 || a + 1 >= cols) {
			return false;
		}
		double sizes[TILE_MAX_COLUMNS];
		int least[TILE_MAX_COLUMNS];
		double sum = 0;
		for (int c = 0, i = 0; c < cols; c++) {
			struct tile_box cell =
				upright ? turned(cells[i]) : cells[i];
			sizes[c] = cell.width;
			sum += cell.width;
			least[c] = TILE_MIN_SIZE;
			for (int r = 0; r < rows[c]; r++, i++) {
				if (!mins) {
					continue;
				}
				struct tile_box min =
					upright ? turned(mins[i]) : mins[i];
				if (min.width > least[c]) {
					least[c] = min.width;
				}
			}
		}
		move_line(&sizes[a], &sizes[a + 1], least[a], least[a + 1], delta);
		for (int c = 0; c < cols; c++) {
			col_weights[c] = sizes[c] * cols / sum;
		}
		return true;
	}

	/* Between two windows of the same column */
	int a = first_edge ? index - 1 : index;
	if (a < first || a + 1 >= first + rows[col]) {
		return false;
	}
	double sum = 0;
	for (int i = first; i < first + rows[col]; i++) {
		row_weights[i] = upright ? cells[i].width : cells[i].height;
		sum += row_weights[i];
	}
	int min_a = 0, min_b = 0;
	if (mins) {
		min_a = upright ? mins[a].width : mins[a].height;
		min_b = upright ? mins[a + 1].width : mins[a + 1].height;
	}
	move_line(&row_weights[a], &row_weights[a + 1],
		smallest(min_a), smallest(min_b), delta);
	for (int i = first; i < first + rows[col]; i++) {
		row_weights[i] = row_weights[i] * rows[col] / sum;
	}
	return true;
}

static int
outside(int v, int start, int size)
{
	return v < start ? start - v : v >= start + size ? v - (start + size) + 1 : 0;
}

int
tile_at(const struct tile_box *cells, int count, int x, int y)
{
	int best = -1;
	long best_away = 0;
	for (int i = 0; i < count; i++) {
		long dx = outside(x, cells[i].x, cells[i].width);
		long dy = outside(y, cells[i].y, cells[i].height);
		long away = dx * dx + dy * dy;
		if (best < 0 || away < best_away) {
			best = i;
			best_away = away;
		}
	}
	return best;
}

static int
overlap(int a, int a_size, int b, int b_size)
{
	int start = a > b ? a : b;
	int end = a + a_size < b + b_size ? a + a_size : b + b_size;
	return end - start;
}

int
tile_neighbor(const struct tile_box *cells, int count, int index,
		enum tile_edge side)
{
	if (index < 0 || index >= count) {
		return -1;
	}
	struct tile_box me = cells[index];
	int best = -1, best_away = 0, best_shared = 0;
	for (int i = 0; i < count; i++) {
		if (i == index) {
			continue;
		}
		struct tile_box o = cells[i];
		int away, shared;
		switch (side) {
		case TILE_LEFT:
			away = me.x - (o.x + o.width);
			break;
		case TILE_RIGHT:
			away = o.x - (me.x + me.width);
			break;
		case TILE_TOP:
			away = me.y - (o.y + o.height);
			break;
		default:
			away = o.y - (me.y + me.height);
			break;
		}
		if (side == TILE_LEFT || side == TILE_RIGHT) {
			shared = overlap(me.y, me.height, o.y, o.height);
		} else {
			shared = overlap(me.x, me.width, o.x, o.width);
		}
		if (away < 0 || shared <= 0) {
			continue;
		}
		if (best < 0 || away < best_away
				|| (away == best_away && shared > best_shared)) {
			best = i;
			best_away = away;
			best_shared = shared;
		}
	}
	return best;
}

int
tile_line_members(const struct tile_box *boxes, int count, int grabbed,
		enum tile_edge edge, int gap, int slop, signed char *side)
{
	bool sideways = edge == TILE_LEFT || edge == TILE_RIGHT;
	bool first_edge = edge == TILE_LEFT || edge == TILE_TOP;
	memset(side, 0, count * sizeof(side[0]));
	if (grabbed < 0 || grabbed >= count) {
		return 0;
	}

	/* The line is where the windows before it end */
	struct tile_box me = sideways ? boxes[grabbed] : turned(boxes[grabbed]);
	int line = first_edge ? me.x - gap : me.x + me.width;
	side[grabbed] = first_edge ? 1 : -1;

	int found = 0;
	bool again = true;
	while (again) {
		again = false;
		for (int i = 0; i < count; i++) {
			if (side[i]) {
				continue;
			}
			struct tile_box box =
				sideways ? boxes[i] : turned(boxes[i]);
			int here = 0;
			if (abs(box.x + box.width - line) <= slop) {
				here = -1;
			} else if (abs(box.x - gap - line) <= slop) {
				here = 1;
			} else {
				continue;
			}
			/* Next to someone who is already moving? */
			for (int j = 0; j < count; j++) {
				if (side[j] != -here) {
					continue;
				}
				struct tile_box o =
					sideways ? boxes[j] : turned(boxes[j]);
				if (overlap(box.y, box.height, o.y, o.height) > 0) {
					side[i] = here;
					found++;
					again = true;
					break;
				}
			}
		}
	}
	return found;
}

int
tile_line_clamp(const struct tile_box *boxes, const struct tile_box *mins,
		const signed char *side, int count, enum tile_edge edge, int delta)
{
	bool sideways = edge == TILE_LEFT || edge == TILE_RIGHT;
	bool stuck_down = false, stuck_up = false;
	int lo = delta, hi = delta;
	for (int i = 0; i < count; i++) {
		if (!side[i]) {
			continue;
		}
		int size = sideways ? boxes[i].width : boxes[i].height;
		int min = mins ? (sideways ? mins[i].width : mins[i].height) : 0;
		int room = size - smallest(min);
		if (room < 0) {
			room = 0;
		}
		if (side[i] < 0 && (!stuck_down || -room > lo)) {
			lo = -room;
			stuck_down = true;
		} else if (side[i] > 0 && (!stuck_up || room < hi)) {
			hi = room;
			stuck_up = true;
		}
	}
	if (stuck_down && delta < lo) {
		delta = lo;
	}
	if (stuck_up && delta > hi) {
		delta = hi;
	}
	return delta;
}
