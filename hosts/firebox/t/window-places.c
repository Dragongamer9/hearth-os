// SPDX-License-Identifier: GPL-2.0-only
/* Firebox: where windows were (src/window-places.c) */
#define _POSIX_C_SOURCE 200809L
#include <setjmp.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <cmocka.h>
#include "window-places.h"

static const int no_frame[4] = {0};

static struct place
app(char *key, int x, int64_t when)
{
	return (struct place){ .kind = PLACE_APP, .key = key, .screen = "DP-1",
		.screen_id = "Dell U2720Q ABC", .desktop = "Desktop 2", .box = { x, 40, 800, 600 },
		.when = when };
}

static void
test_saves_and_reads_back(void **state)
{
	(void)state;
	struct places a = {0}, b = {0};
	struct place p = app("foot", -20, 5);
	p.maximized = 3;
	p.tiled = 9;
	p.all_desktops = true;
	p.region = "left-third";
	places_put(&a, &p);
	/* anything can be in a name */
	p = app("a\tb\nc%d –", 7, 6);
	p.desktop = "-";
	places_put(&a, &p);
	p.kind = PLACE_OPEN;
	places_put(&a, &p);
	places_put(&a, &p);
	places_put(&a, &(struct place){ .kind = PLACE_SESSION, .owner = "abc", .key = "" });

	char *text = places_write(&a);
	assert_true(places_read(&b, text, strlen(text)));
	assert_int_equal(b.count, 5);
	struct place *q = places_get(&b, PLACE_APP, "", "foot");
	assert_non_null(q);
	assert_int_equal(q->box.x, -20);
	assert_int_equal(q->maximized, 3);
	assert_int_equal(q->tiled, 9);
	assert_true(q->all_desktops);
	assert_string_equal(q->region, "left-third");
	assert_string_equal(q->screen_id, "Dell U2720Q ABC");
	q = places_get(&b, PLACE_APP, NULL, "a\tb\nc%d –");
	assert_non_null(q);
	assert_string_equal(q->desktop, "-");
	assert_string_equal(q->region, "");
	assert_non_null(places_get(&b, PLACE_SESSION, "abc", ""));
	char *again = places_write(&b);
	assert_string_equal(text, again);
	free(text);
	free(again);
	places_clear(&a);
	places_clear(&b);
}

static void
test_broken_files_are_not_half_used(void **state)
{
	(void)state;
	struct places a = {0}, b = {0};
	struct place p = app("foot", 1, 1);
	places_put(&a, &p);
	p.key = "firefox";
	places_put(&a, &p);
	char *text = places_write(&a);
	size_t len = strlen(text);
	/* cut off anywhere */
	for (size_t i = 0; i < len; i++) {
		assert_false(places_read(&b, text, i));
		assert_int_equal(b.count, 0);
	}
	/* any one byte changed to something odd never crashes */
	for (size_t i = 0; i < len; i++) {
		char *odd = strdup(text);
		for (const char *c = "\t\n%-9\xff"; *c; c++) {
			odd[i] = *c;
			places_read(&b, odd, len);
		}
		free(odd);
	}
	const char *bad[] = {
		"", "{}", "garbage\n", "firebox-places 2\nend\t0\n", "firebox-places 1\nend\t1\n",
		"firebox-places 1\napp\t-\tfoot\t-\t-\t-\t-\t0\t0\t9999999\t5\t0\t0\t0\t0\nend\t1\n",
		"firebox-places 1\napp\t-\tfoot\t-\t-\t-\t-\t0\t0\t5\tx\t0\t0\t0\t0\nend\t1\n",
		"firebox-places 1\napp\t-\tfo%0\t-\t-\t-\t-\t0\t0\t5\t5\t0\t0\t0\t0\nend\t1\n",
		"firebox-places 1\nwhat\t-\tfoot\t-\t-\t-\t-\t0\t0\t5\t5\t0\t0\t0\t0\nend\t1\n",
	};
	for (size_t i = 0; i < sizeof(bad) / sizeof(bad[0]); i++) {
		assert_false(places_read(&b, bad[i], strlen(bad[i])));
	}
	const char *good = "firebox-places 1\napp\t-\tfoot\t-\t-\t-\t-\t0\t0\t5\t5\t0\t0\t0\t0\nend\t1\n";
	assert_true(places_read(&b, good, strlen(good)));
	free(text);
	places_clear(&a);
	places_clear(&b);
}

static void
test_the_list_stays_small(void **state)
{
	(void)state;
	struct places a = {0};
	char key[400];
	for (int i = 0; i < 1000; i++) {
		memset(key, 'x', sizeof(key));
		snprintf(key + 380, 20, "%d", i);
		memmove(key, key + 380, strlen(key + 380));
		key[399] = '\0';
		struct place p = app(key, i, i);
		places_put(&a, &p);
		p.kind = PLACE_OPEN;
		places_put(&a, &p);
		p.kind = PLACE_SESSION;
		p.owner = key;
		p.key = "";
		places_put(&a, &p);
		p.key = "window";
		places_put(&a, &p);
	}
	assert_true(a.count <= PLACES_APPS_MAX + PLACES_OPEN_MAX + PLACES_SESSIONS_MAX * 2);
	char *text = places_write(&a);
	assert_true(strlen(text) < PLACES_FILE_MAX);
	struct places b = {0};
	assert_true(places_read(&b, text, strlen(text)));
	free(text);

	/* the newest stays, the longest unused goes */
	places_clear(&a);
	for (int i = 0; i < PLACES_APPS_MAX + 1; i++) {
		snprintf(key, sizeof(key), "app%d", i);
		struct place p = app(key, i, i == 0 ? 5000 : i);
		places_put(&a, &p);
	}
	assert_non_null(places_get(&a, PLACE_APP, NULL, "app0"));
	assert_null(places_get(&a, PLACE_APP, NULL, "app1"));
	places_clear(&a);
	places_clear(&b);
}

static void
test_key(void **state)
{
	(void)state;
	assert_null(places_key("", NULL, "x", false));
	char *k = places_key("firefox", NULL, "My letter - Firefox", false);
	assert_string_equal(k, "firefox");   /* no titles for apps */
	free(k);
	k = places_key("Gimp", "gimp-toolbox", NULL, false);
	assert_string_equal(k, "Gimp|gimp-toolbox");
	free(k);
	k = places_key("org.quickshell", NULL, "Taxes – 2026 – Files", true);
	assert_string_equal(k, "org.quickshell|Files");
	free(k);
	k = places_key("org.quickshell", NULL, "Hearth Settings", true);
	assert_string_equal(k, "org.quickshell|Hearth Settings");
	free(k);
	k = places_hidden_name("Letter to Sam.odt");
	assert_int_equal(strlen(k), 16);
	assert_null(strstr(k, "Sam"));
	free(k);
	assert_true(places_left_alone("steam_app_489830"));
	assert_true(places_left_alone("gamescope"));
	assert_true(places_left_alone(NULL));
	assert_false(places_left_alone("firefox"));
}

static void
assert_box(struct place_box b, int x, int y, int w, int h)
{
	assert_int_equal(b.x, x);
	assert_int_equal(b.y, y);
	assert_int_equal(b.width, w);
	assert_int_equal(b.height, h);
}

static void
test_fits_the_screen(void **state)
{
	(void)state;
	struct place_box area = { 1920, 0, 1280, 680 };
	int frame[4] = { 30, 1, 1, 1 };
	/* it fits: nothing changes */
	assert_box(places_fit((struct place_box){ 2000, 100, 500, 400 }, area, frame), 2000, 100, 500, 400);
	/* off the right and the bottom */
	assert_box(places_fit((struct place_box){ 3500, 900, 500, 400 }, area, frame), 2699, 279, 500, 400);
	/* bigger than the screen */
	assert_box(places_fit((struct place_box){ 0, 0, 3000, 2000 }, area, frame), 1921, 30, 1278, 649);
	/* above it: the title bar is always reachable */
	assert_box(places_fit((struct place_box){ 2000, -50, 500, 400 }, area, frame), 2000, 30, 500, 400);
}

static void
test_a_second_window_goes_beside(void **state)
{
	(void)state;
	struct place_box area = { 0, 0, 1000, 800 };
	struct place_box taken[40];
	struct place_box first = { 100, 100, 400, 300 };
	taken[0] = first;
	struct place_box b = places_beside(first, taken, 1, 30, area);
	assert_box(b, 130, 130, 400, 300);
	/* none lands just on another, and all stay on the screen */
	for (int n = 1; n < 40; n++) {
		b = places_beside(first, taken, n, 30, area);
		assert_true(b.x >= 0 && b.y >= 0 && b.x + b.width <= 1000 && b.y + b.height <= 800);
		for (int i = 0; i < n; i++) {
			assert_false(abs(b.x - taken[i].x) < 15 && abs(b.y - taken[i].y) < 15);
		}
		taken[n] = b;
	}
	/* as big as the screen: it ends, on top */
	first = (struct place_box){ 0, 0, 1000, 800 };
	b = places_beside(first, &first, 1, 30, area);
	assert_box(places_fit(b, area, no_frame), 0, 0, 1000, 800);
	/* nothing there: it stays */
	assert_box(places_beside(first, NULL, 0, 30, area), 0, 0, 1000, 800);
}

static void
test_tabs(void **state)
{
	(void)state;
	assert_int_equal(tabs_width(1000, 2), 220);
	assert_int_equal(tabs_index(1000, 2, 0), 0);
	assert_int_equal(tabs_index(1000, 2, 219), 0);
	assert_int_equal(tabs_index(1000, 2, 220), 1);
	assert_int_equal(tabs_index(1000, 2, 440), -1);
	assert_int_equal(tabs_index(1000, 2, -1), -1);
	/* narrow: every tab can still be reached, and the end moves the group */
	for (int free_width = 41; free_width < 700; free_width++) {
		for (int n = 1; n <= 16; n++) {
			int w = tabs_width(free_width, n);
			assert_true(w * n + 40 <= free_width);
			if (w) {
				assert_int_equal(tabs_index(free_width, n, w * n - 1), n - 1);
			}
		}
	}
	assert_int_equal(tabs_width(20, 3), 0);
	assert_int_equal(tabs_index(20, 3, 5), -1);
}

int
main(void)
{
	const struct CMUnitTest tests[] = {
		cmocka_unit_test(test_saves_and_reads_back),
		cmocka_unit_test(test_broken_files_are_not_half_used),
		cmocka_unit_test(test_the_list_stays_small),
		cmocka_unit_test(test_key),
		cmocka_unit_test(test_fits_the_screen),
		cmocka_unit_test(test_a_second_window_goes_beside),
		cmocka_unit_test(test_tabs),
	};
	return cmocka_run_group_tests(tests, NULL, NULL);
}
