// SPDX-License-Identifier: GPL-2.0-only
#define _POSIX_C_SOURCE 200809L
#include <setjmp.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <cmocka.h>
#include "tiling-layout.h"

#define GAP 6

static const struct tile_box wide = { .x = 10, .y = 40, .width = 1901, .height = 1027 };
static const struct tile_box upright = { .x = 0, .y = 0, .width = 1080, .height = 1913 };

/* Nobody overlaps, everyone is inside, and only the gaps are left over */
static void
check_full(struct tile_box area, const struct tile_box *cells, int n)
{
	for (int i = 0; i < n; i++) {
		assert_true(cells[i].width > 0 && cells[i].height > 0);
		assert_true(cells[i].x >= area.x && cells[i].y >= area.y);
		assert_true(cells[i].x + cells[i].width <= area.x + area.width);
		assert_true(cells[i].y + cells[i].height <= area.y + area.height);
	}
	for (int y = area.y; y < area.y + area.height; y += 3) {
		for (int x = area.x; x < area.x + area.width; x += 3) {
			int in = 0, near = 0;
			for (int i = 0; i < n; i++) {
				const struct tile_box *c = &cells[i];
				in += x >= c->x && x < c->x + c->width
					&& y >= c->y && y < c->y + c->height;
				near += x >= c->x - GAP && x < c->x + c->width + GAP
					&& y >= c->y - GAP && y < c->y + c->height + GAP;
			}
			assert_true(in <= 1);
			assert_true(near >= 1);
		}
	}
}

static void
test_fills_the_screen(void **state)
{
	struct tile_box cells[40];
	for (int kind = TILE_MAIN; kind <= TILE_EVEN; kind++) {
		for (int n = 1; n <= 17; n++) {
			tile_arrange(kind, wide, GAP, n, NULL, NULL, NULL, cells);
			check_full(wide, cells, n);
			tile_arrange(kind, upright, GAP, n, NULL, NULL, NULL, cells);
			check_full(upright, cells, n);
		}
	}
}

static void
test_shapes(void **state)
{
	struct tile_box c[6];
	tile_arrange(TILE_MAIN, wide, GAP, 1, NULL, NULL, NULL, c);
	assert_memory_equal(&c[0], &wide, sizeof(wide));

	tile_arrange(TILE_MAIN, wide, GAP, 4, NULL, NULL, NULL, c);
	assert_int_equal(c[0].height, wide.height);
	assert_true(c[0].width > c[1].width);
	assert_int_equal(c[1].x, c[3].x);
	assert_true(c[1].y < c[2].y && c[2].y < c[3].y);

	/* the big one is on top on an upright screen */
	tile_arrange(TILE_MAIN, upright, GAP, 3, NULL, NULL, NULL, c);
	assert_int_equal(c[0].width, upright.width);
	assert_int_equal(c[1].y, c[2].y);

	tile_arrange(TILE_EVEN, wide, GAP, 4, NULL, NULL, NULL, c);
	for (int i = 1; i < 4; i++) {
		assert_in_range(c[i].width - c[0].width + 1, 0, 2);
		assert_in_range(c[i].height - c[0].height + 1, 0, 2);
	}
	/* three side by side where there's room */
	tile_arrange(TILE_EVEN, wide, GAP, 3, NULL, NULL, NULL, c);
	assert_true(c[0].y == c[1].y && c[1].y == c[2].y);
	struct tile_box small = { .width = 1280, .height = 800 };
	tile_arrange(TILE_EVEN, small, GAP, 3, NULL, NULL, NULL, c);
	assert_int_equal(c[0].height, 800);
	assert_int_equal(c[1].x, c[2].x);
}

static void
test_mins(void **state)
{
	struct tile_box c[3], mins[3] = {{0}};
	mins[1].width = 1100;
	mins[2].height = 700;
	tile_arrange(TILE_MAIN, wide, GAP, 3, NULL, NULL, mins, c);
	check_full(wide, c, 3);
	assert_int_equal(c[1].width, 1100);
	assert_int_equal(c[2].height, 700);
	/* more than there is: shared out as if nobody had asked */
	mins[0].width = 1500;
	tile_arrange(TILE_MAIN, wide, GAP, 3, NULL, NULL, mins, c);
	check_full(wide, c, 3);
	/* a tiny screen still gives everyone something */
	struct tile_box tiny = { .width = 20, .height = 10 };
	tile_arrange(TILE_EVEN, tiny, GAP, 3, NULL, NULL, NULL, c);
	assert_true(c[0].width > 0 && c[2].width > 0 && c[2].height > 0);
}

static void
test_drag(void **state)
{
	struct tile_box from[4], to[4];
	double cols[TILE_MAX_COLUMNS] = {0}, rows[4] = {1, 1, 1, 1};
	tile_arrange(TILE_MAIN, wide, GAP, 4, cols, rows, NULL, from);

	/* the outer edges have nobody to share with */
	assert_false(tile_drag_edge(TILE_MAIN, wide, GAP, 4, from, NULL, 0, TILE_LEFT, 50, cols, rows));
	assert_false(tile_drag_edge(TILE_MAIN, wide, GAP, 4, from, NULL, 0, TILE_TOP, 50, cols, rows));
	assert_false(tile_drag_edge(TILE_MAIN, wide, GAP, 4, from, NULL, 1, TILE_TOP, 50, cols, rows));
	assert_false(tile_drag_edge(TILE_MAIN, wide, GAP, 4, from, NULL, 3, TILE_BOTTOM, 50, cols, rows));

	/* the line between the big one and the stack */
	assert_true(tile_drag_edge(TILE_MAIN, wide, GAP, 4, from, NULL, 0, TILE_RIGHT, -200, cols, rows));
	tile_arrange(TILE_MAIN, wide, GAP, 4, cols, rows, NULL, to);
	check_full(wide, to, 4);
	assert_int_equal(to[0].width, from[0].width - 200);
	assert_int_equal(to[2].width, from[2].width + 200);

	/* the same line from the other side */
	assert_true(tile_drag_edge(TILE_MAIN, wide, GAP, 4, to, NULL, 2, TILE_LEFT, 200, cols, rows));
	tile_arrange(TILE_MAIN, wide, GAP, 4, cols, rows, NULL, to);
	assert_int_equal(to[0].width, from[0].width);

	/* between two in the stack: the third stays */
	assert_true(tile_drag_edge(TILE_MAIN, wide, GAP, 4, to, NULL, 1, TILE_BOTTOM, 77, cols, rows));
	tile_arrange(TILE_MAIN, wide, GAP, 4, cols, rows, NULL, to);
	check_full(wide, to, 4);
	assert_int_equal(to[1].height, from[1].height + 77);
	assert_int_equal(to[2].height, from[2].height - 77);
	assert_memory_equal(&to[3], &from[3], sizeof(to[3]));

	/* it stops at the smallest size */
	assert_true(tile_drag_edge(TILE_MAIN, wide, GAP, 4, to, NULL, 0, TILE_RIGHT, 5000, cols, rows));
	tile_arrange(TILE_MAIN, wide, GAP, 4, cols, rows, NULL, to);
	check_full(wide, to, 4);
	assert_int_equal(to[1].width, TILE_MIN_SIZE);

	/* an upright screen: the big one's bottom edge */
	memset(cols, 0, sizeof(cols));
	tile_arrange(TILE_MAIN, upright, GAP, 3, cols, NULL, NULL, from);
	assert_true(tile_drag_edge(TILE_MAIN, upright, GAP, 3, from, NULL, 0, TILE_BOTTOM, 100, cols, rows));
	tile_arrange(TILE_MAIN, upright, GAP, 3, cols, NULL, NULL, to);
	assert_int_equal(to[0].height, from[0].height + 100);
	assert_int_equal(to[2].height, from[2].height - 100);
}

static void
test_find(void **state)
{
	struct tile_box c[4];
	tile_arrange(TILE_MAIN, wide, GAP, 4, NULL, NULL, NULL, c);
	assert_int_equal(tile_at(c, 4, 20, 50), 0);
	assert_int_equal(tile_at(c, 4, c[2].x + 5, c[2].y + 5), 2);
	/* in a gap, and off the screen: the nearest */
	assert_int_equal(tile_at(c, 4, c[2].x + 5, c[2].y - 1), 2);
	assert_int_equal(tile_at(c, 4, 9000, 9000), 3);
	assert_int_equal(tile_at(c, 0, 1, 1), -1);

	assert_int_equal(tile_neighbor(c, 4, 0, TILE_LEFT), -1);
	assert_int_equal(tile_neighbor(c, 4, 2, TILE_LEFT), 0);
	assert_int_equal(tile_neighbor(c, 4, 2, TILE_TOP), 1);
	assert_int_equal(tile_neighbor(c, 4, 2, TILE_BOTTOM), 3);
	assert_int_equal(tile_neighbor(c, 4, 3, TILE_BOTTOM), -1);
	assert_in_range(tile_neighbor(c, 4, 0, TILE_RIGHT), 1, 3);
}

static void
test_snapped_line(void **state)
{
	/* the left half, and two quarters on the right, one more elsewhere */
	struct tile_box b[4] = {
		{ 6, 6, 951, 1028 }, { 963, 6, 951, 511 },
		{ 963, 523, 951, 511 }, { 300, 300, 400, 300 },
	};
	signed char side[4];
	assert_int_equal(tile_line_members(b, 4, 0, TILE_RIGHT, GAP, 3, side), 2);
	assert_int_equal(side[0], -1);
	assert_int_equal(side[1], 1);
	assert_int_equal(side[2], 1);
	assert_int_equal(side[3], 0);
	/* from one quarter: the half moves, and so does the other quarter */
	assert_int_equal(tile_line_members(b, 4, 1, TILE_LEFT, GAP, 3, side), 2);
	assert_int_equal(side[2], 1);
	/* between the quarters: only they do */
	assert_int_equal(tile_line_members(b, 4, 1, TILE_BOTTOM, GAP, 3, side), 1);
	assert_int_equal(side[0], 0);
	/* the end of the screen */
	assert_int_equal(tile_line_members(b, 4, 1, TILE_RIGHT, GAP, 3, side), 0);

	tile_line_members(b, 4, 0, TILE_RIGHT, GAP, 3, side);
	assert_int_equal(tile_line_clamp(b, NULL, side, 4, TILE_RIGHT, 100), 100);
	assert_int_equal(tile_line_clamp(b, NULL, side, 4, TILE_RIGHT, 2000), 951 - TILE_MIN_SIZE);
	assert_int_equal(tile_line_clamp(b, NULL, side, 4, TILE_RIGHT, -2000), TILE_MIN_SIZE - 951);
	struct tile_box mins[4] = {{0}};
	mins[2].width = 900;
	assert_int_equal(tile_line_clamp(b, mins, side, 4, TILE_RIGHT, 100), 51);

	/* four quarters: the top line moves alone */
	struct tile_box q[4] = {
		{ 6, 6, 951, 511 }, { 963, 6, 951, 511 },
		{ 6, 523, 951, 511 }, { 963, 523, 951, 511 },
	};
	assert_int_equal(tile_line_members(q, 4, 0, TILE_RIGHT, GAP, 3, side), 1);
	assert_int_equal(side[1], 1);
	assert_int_equal(side[3], 0);
}

int
main(int argc, char **argv)
{
	const struct CMUnitTest tests[] = {
		cmocka_unit_test(test_fills_the_screen),
		cmocka_unit_test(test_shapes),
		cmocka_unit_test(test_mins),
		cmocka_unit_test(test_drag),
		cmocka_unit_test(test_find),
		cmocka_unit_test(test_snapped_line),
	};

	return cmocka_run_group_tests(tests, NULL, NULL);
}
