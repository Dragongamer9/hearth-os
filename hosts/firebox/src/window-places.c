// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox: the list of where windows were. See window-places.h.
 *
 * The file is plain text, one window a line, fields split by tabs, and ends
 * with a line that counts them, so a file that was cut off is never half used:
 *
 *	firebox-places 1
 *	app <owner> <key> <screen> <screen id> <desktop> <region> x y w h max tiled all when
 *	end <lines>
 */
#define _POSIX_C_SOURCE 200809L
#include "window-places.h"
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include "common/mem.h"

#define HEADER "firebox-places 1"
#define NUMBER_MAX 100000

static const char *const kind_names[PLACE_KINDS] = { "app", "open", "session" };

static bool
same(const char *a, const char *b)
{
	return !strcmp(a ? a : "", b ? b : "");
}

/* A copy no longer than PLACES_TEXT_MAX, never cut inside a UTF-8 letter */
static char *
text_copy(const char *text)
{
	if (!text) {
		text = "";
	}
	size_t len = strlen(text);
	if (len > PLACES_TEXT_MAX) {
		len = PLACES_TEXT_MAX;
		while (len > 0 && ((unsigned char)text[len] & 0xc0) == 0x80) {
			len--;
		}
	}
	char *copy = xzalloc(len + 1);
	memcpy(copy, text, len);
	return copy;
}

static void
place_free(struct place *place)
{
	zfree(place->owner);
	zfree(place->key);
	zfree(place->screen);
	zfree(place->screen_id);
	zfree(place->desktop);
	zfree(place->region);
}

static void
remove_at(struct places *places, int i)
{
	place_free(&places->items[i]);
	places->count--;
	memmove(&places->items[i], &places->items[i + 1],
		(places->count - i) * sizeof(places->items[0]));
}

void
places_clear(struct places *places)
{
	for (int i = 0; i < places->count; i++) {
		place_free(&places->items[i]);
	}
	free(places->items);
	*places = (struct places){0};
}

struct place *
places_get(struct places *places, enum place_kind kind, const char *owner,
		const char *key)
{
	for (int i = 0; i < places->count; i++) {
		struct place *place = &places->items[i];
		if (place->kind == kind && same(place->owner, owner)
				&& same(place->key, key)) {
			return place;
		}
	}
	return NULL;
}

void
places_remove(struct places *places, enum place_kind kind, const char *owner,
		const char *key)
{
	for (int i = places->count - 1; i >= 0; i--) {
		struct place *place = &places->items[i];
		if (place->kind == kind && (!owner || same(place->owner, owner))
				&& (!key || same(place->key, key))) {
			remove_at(places, i);
		}
	}
}

static bool
is_session(const struct place *place)
{
	return place->kind == PLACE_SESSION && !*place->key;
}

/* Makes room for one more like "from": the longest unused one goes */
static void
make_room(struct places *places, const struct place *from)
{
	bool session = from->kind == PLACE_SESSION && (!from->key || !*from->key);
	int limit = from->kind == PLACE_APP ? PLACES_APPS_MAX
		: from->kind == PLACE_OPEN ? PLACES_OPEN_MAX
		: session ? PLACES_SESSIONS_MAX : PLACES_NAMES_MAX;
	int nr = 0, oldest = -1;
	for (int i = 0; i < places->count; i++) {
		struct place *place = &places->items[i];
		if (place->kind != from->kind) {
			continue;
		}
		if (place->kind == PLACE_SESSION && (is_session(place) != session
				|| (!session && !same(place->owner, from->owner)))) {
			continue;
		}
		nr++;
		if (oldest < 0 || place->when < places->items[oldest].when) {
			oldest = i;
		}
	}
	if (nr < limit) {
		return;
	}
	if (session) {
		/* its windows go with it */
		char *owner = xstrdup(places->items[oldest].owner);
		places_remove(places, PLACE_SESSION, owner, NULL);
		free(owner);
	} else {
		remove_at(places, oldest);
	}
}

struct place *
places_put(struct places *places, const struct place *from)
{
	struct place next = *from;
	next.owner = text_copy(from->owner);
	next.key = text_copy(from->key);
	next.screen = text_copy(from->screen);
	next.screen_id = text_copy(from->screen_id);
	next.desktop = text_copy(from->desktop);
	next.region = text_copy(from->region);

	struct place *place = next.kind == PLACE_OPEN ? NULL
		: places_get(places, next.kind, next.owner, next.key);
	if (!place) {
		make_room(places, &next);
		if (places->count == places->size) {
			places->size = places->size ? places->size * 2 : 16;
			places->items = xrealloc(places->items,
				places->size * sizeof(places->items[0]));
		}
		place = &places->items[places->count++];
	} else {
		place_free(place);
	}
	*place = next;
	return place;
}

/* ---------------------------------------------------------------- the file */

struct text {
	char *data;
	size_t len, size;
};

static void
add(struct text *text, const char *s, size_t len)
{
	if (text->len + len + 1 > text->size) {
		text->size = (text->len + len + 1) * 2;
		text->data = xrealloc(text->data, text->size);
	}
	memcpy(text->data + text->len, s, len);
	text->len += len;
	text->data[text->len] = '\0';
}

/* A tab, then the text with anything that could break the line as %XX ("-" when it's empty) */
static void
add_field(struct text *text, const char *s)
{
	add(text, "\t", 1);
	if (!s || !*s) {
		add(text, "-", 1);
		return;
	}
	bool dash = !strcmp(s, "-");
	for (; *s; s++) {
		unsigned char c = *s;
		if (c < 0x20 || c == '%' || c == 0x7f || dash) {
			char hex[4];
			snprintf(hex, sizeof(hex), "%%%02X", c);
			add(text, hex, 3);
		} else {
			add(text, s, 1);
		}
	}
}

char *
places_write(const struct places *places)
{
	struct text text = {0};
	add(&text, HEADER "\n", strlen(HEADER) + 1);
	for (int i = 0; i < places->count; i++) {
		const struct place *p = &places->items[i];
		add(&text, kind_names[p->kind], strlen(kind_names[p->kind]));
		add_field(&text, p->owner);
		add_field(&text, p->key);
		add_field(&text, p->screen);
		add_field(&text, p->screen_id);
		add_field(&text, p->desktop);
		add_field(&text, p->region);
		char numbers[200];
		int len = snprintf(numbers, sizeof(numbers),
			"\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%lld\n", p->box.x, p->box.y,
			p->box.width, p->box.height, p->maximized, p->tiled,
			p->all_desktops, (long long)p->when);
		add(&text, numbers, len);
	}
	char end[32];
	int len = snprintf(end, sizeof(end), "end\t%d\n", places->count);
	add(&text, end, len);
	return text.data;
}

static int
hex_digit(char c)
{
	return c >= '0' && c <= '9' ? c - '0' : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
}

/* Undoes add_field(), in place */
static bool
unescape(char *s)
{
	if (!strcmp(s, "-")) {
		*s = '\0';
		return true;
	}
	char *to = s;
	for (; *s; s++) {
		if (*s != '%') {
			*to++ = *s;
			continue;
		}
		int high = hex_digit(s[1]);
		int low = high < 0 ? -1 : hex_digit(s[2]);
		if (low < 0 || !(high | low)) {
			return false;
		}
		*to++ = (char)(high << 4 | low);
		s += 2;
	}
	*to = '\0';
	return true;
}

static bool
number(const char *s, long long low, long long high, long long *out)
{
	char *end;
	errno = 0;
	*out = strtoll(s, &end, 10);
	return end != s && !*end && !errno && *out >= low && *out <= high;
}

static bool
read_line(struct places *places, char *line)
{
	enum { FIELDS = 15 };
	char *fields[FIELDS];
	int nr = 0;
	for (char *p = line; p; nr++) {
		if (nr == FIELDS) {
			return false;
		}
		fields[nr] = p;
		p = strchr(p, '\t');
		if (p) {
			*p++ = '\0';
		}
	}
	if (nr != FIELDS) {
		return false;
	}
	struct place place = { .kind = PLACE_KINDS };
	for (int i = 0; i < PLACE_KINDS; i++) {
		if (!strcmp(fields[0], kind_names[i])) {
			place.kind = i;
		}
	}
	if (place.kind == PLACE_KINDS) {
		return false;
	}
	for (int i = 1; i <= 6; i++) {
		if (!unescape(fields[i])) {
			return false;
		}
	}
	long long n[8];
	for (int i = 0; i < 8; i++) {
		long long low = i < 2 ? -NUMBER_MAX : 0;
		long long high = i < 4 ? NUMBER_MAX : i == 4 ? 3 : i == 5 ? 255
			: i == 6 ? 1 : INT64_MAX;
		if (!number(fields[7 + i], low, high, &n[i])) {
			return false;
		}
	}
	place.owner = fields[1];
	place.key = fields[2];
	place.screen = fields[3];
	place.screen_id = fields[4];
	place.desktop = fields[5];
	place.region = fields[6];
	place.box = (struct place_box){ n[0], n[1], n[2], n[3] };
	place.maximized = n[4];
	place.tiled = n[5];
	place.all_desktops = n[6];
	place.when = n[7];
	places_put(places, &place);
	return true;
}

bool
places_read(struct places *places, const char *text, size_t len)
{
	places_clear(places);
	if (len > PLACES_FILE_MAX || memchr(text, '\0', len)) {
		return false;
	}
	char *copy = xzalloc(len + 1);
	memcpy(copy, text, len);

	bool ok = false;
	int lines = -1;
	for (char *line = copy; line && *line; ) {
		char *next = strchr(line, '\n');
		if (!next) {
			break;   /* every line ends with one: this was cut off */
		}
		*next++ = '\0';
		if (lines < 0) {
			if (strcmp(line, HEADER)) {
				break;
			}
			lines = 0;
		} else if (!strncmp(line, "end\t", 4)) {
			long long nr;
			ok = number(line + 4, 0, NUMBER_MAX, &nr) && nr == lines && !*next;
			break;
		} else if (!read_line(places, line)) {
			break;
		} else {
			lines++;
		}
		line = next;
	}
	free(copy);
	if (!ok) {
		places_clear(places);
	}
	return ok;
}

/* ---------------------------------------------------------------- which window */

char *
places_key(const char *app_id, const char *role, const char *title, bool by_title)
{
	if (!app_id || !*app_id) {
		return NULL;
	}
	const char *more = role && *role ? role : NULL;
	if (by_title) {
		static const char *const dashes[] = { " – ", " — ", " - " };
		more = title && *title ? title : NULL;
		for (size_t i = 0; more && i < sizeof(dashes) / sizeof(dashes[0]); i++) {
			for (const char *p; (p = strstr(more, dashes[i])); ) {
				more = p + strlen(dashes[i]);
			}
		}
	}
	size_t len = strlen(app_id) + (more ? strlen(more) + 1 : 0) + 1;
	char *key = xzalloc(len);
	snprintf(key, len, "%s%s%s", app_id, more ? "|" : "", more ? more : "");
	char *cut = text_copy(key);
	free(key);
	return cut;
}

char *
places_hidden_name(const char *name)
{
	/* FNV-1a, 64 bits */
	uint64_t hash = 0xcbf29ce484222325u;
	for (const unsigned char *p = (const unsigned char *)name; *p; p++) {
		hash = (hash ^ *p) * 0x100000001b3u;
	}
	char *hidden = xzalloc(17);
	snprintf(hidden, 17, "%016llx", (unsigned long long)hash);
	return hidden;
}

bool
places_left_alone(const char *app_id)
{
	static const char *const starts[] = {
		"steam_app_", "steam_proton", "gamescope", "hearth-capture-pill",
	};
	if (!app_id || !*app_id) {
		return true;
	}
	for (size_t i = 0; i < sizeof(starts) / sizeof(starts[0]); i++) {
		if (!strncasecmp(app_id, starts[i], strlen(starts[i]))) {
			return true;
		}
	}
	return false;
}

/* ---------------------------------------------------------------- where on the screen */

static void
fit_side(int *pos, int *size, int area_pos, int area_size, int before, int after)
{
	int room = area_size - before - after;
	if (room <= 0) {
		return;
	}
	if (*size > room) {
		*size = room;
	}
	int last = area_pos + area_size - after - *size;
	if (*pos > last) {
		*pos = last;
	}
	if (*pos < area_pos + before) {
		*pos = area_pos + before;
	}
}

struct place_box
places_fit(struct place_box box, struct place_box area, const int frame[4])
{
	fit_side(&box.x, &box.width, area.x, area.width, frame[3], frame[1]);
	fit_side(&box.y, &box.height, area.y, area.height, frame[0], frame[2]);
	return box;
}

struct place_box
places_beside(struct place_box box, const struct place_box *taken, int nr_taken,
		int step, struct place_box area)
{
	if (step < 2) {
		step = 2;
	}
	int column = 0;
	for (int tries = 0; tries < 200; tries++) {
		bool on_top = false;
		for (int i = 0; i < nr_taken && !on_top; i++) {
			on_top = abs(box.x - taken[i].x) < step / 2
				&& abs(box.y - taken[i].y) < step / 2;
		}
		if (!on_top) {
			break;
		}
		box.x += step;
		box.y += step;
		if (box.x + box.width > area.x + area.width
				|| box.y + box.height > area.y + area.height) {
			/* off the screen: again from its corner, a little further along each time */
			box.x = area.x + step * column++;
			box.y = area.y;
			if (box.x + box.width > area.x + area.width) {
				/* as good as the whole screen: it can only go on top */
				box.x = area.x;
				break;
			}
		}
	}
	return box;
}

/* ---------------------------------------------------------------- tabs */

#define TAB_MAX 220
#define TAB_HANDLE 40   /* always left free, to move the group by */

int
tabs_width(int free_width, int nr_tabs)
{
	if (nr_tabs <= 0 || free_width <= TAB_HANDLE) {
		return 0;
	}
	int width = (free_width - TAB_HANDLE) / nr_tabs;
	return width > TAB_MAX ? TAB_MAX : width;
}

int
tabs_index(int free_width, int nr_tabs, int x)
{
	int width = tabs_width(free_width, nr_tabs);
	if (width <= 0 || x < 0 || x >= width * nr_tabs) {
		return -1;
	}
	return x / width;
}
