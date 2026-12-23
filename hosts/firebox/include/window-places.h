/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox (Hearth's compositor, based on labwc): the list of where windows
 * were, and the sums that put them back on a screen. No Wayland in here, so
 * t/window-places.c can test it by itself; window-memory.c and
 * session-management.c use it.
 */
#ifndef FIREBOX_WINDOW_PLACES_H
#define FIREBOX_WINDOW_PLACES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define PLACES_APPS_MAX 200      /* apps' last places */
#define PLACES_OPEN_MAX 48       /* windows open last time */
#define PLACES_SESSIONS_MAX 48   /* apps that keep their own sessions */
#define PLACES_NAMES_MAX 32      /* windows in one of those */
#define PLACES_TEXT_MAX 200      /* the longest name kept */
#define PLACES_FILE_MAX (256 * 1024)

enum place_kind {
	PLACE_APP = 0,   /* where an app's window was last (key: the app) */
	PLACE_OPEN,      /* a window that was open last time (key: the app; many) */
	PLACE_SESSION,   /* owner: the session, key: the window in it ("" = the session itself) */
	PLACE_KINDS,
};

struct place_box {
	int x, y, width, height;
};

struct place {
	enum place_kind kind;
	char *owner, *key;
	char *screen, *screen_id;   /* the connector (DP-1), and the screen's make, model and serial number */
	char *desktop;
	char *region;               /* the snap region's name, or "" */
	struct place_box box;       /* the window's own size and place, from its screen's corner */
	int maximized;              /* enum view_axis */
	int tiled;                  /* enum lab_edge */
	bool all_desktops;
	int64_t when;               /* the day it was last used (seconds), for which to forget first */
	bool used;                  /* not saved: this window is back (PLACE_OPEN) */
};

struct places {
	struct place *items;
	int count, size;
};

void places_clear(struct places *places);

struct place *places_get(struct places *places, enum place_kind kind,
	const char *owner, const char *key);

/*
 * Adds a place or changes the one that's there (PLACE_OPEN always adds). The
 * texts are copied. Over the limit, the longest unused one goes. Never keeps
 * the pointer it returns: the next change can move it.
 */
struct place *places_put(struct places *places, const struct place *from);

/* key NULL: everything of that owner; owner NULL too: everything of that kind */
void places_remove(struct places *places, enum place_kind kind,
	const char *owner, const char *key);

/* A new one-string copy of the whole list as it's saved. */
char *places_write(const struct places *places);

/* Reads a saved list. False: it's broken (or newer), and places is empty. */
bool places_read(struct places *places, const char *text, size_t len);

/*
 * Which window of an app this is: the app, its role when it has one and, for
 * apps that share one app id (by_title: Mantel's own windows), the last part
 * of the title ("Downloads – Files" is "Files"). NULL: nothing to go by.
 */
char *places_key(const char *app_id, const char *role, const char *title,
	bool by_title);

/* A short name for a name that isn't to be written down (an app's own window name) */
char *places_hidden_name(const char *name);

/* Windows never moved: games, launchers of games, and Hearth's own little helpers */
bool places_left_alone(const char *app_id);

/* The box made to fit in area, with its frame (top, right, bottom, left) around it. */
struct place_box places_fit(struct place_box box, struct place_box area,
	const int frame[4]);

/* The box moved down and right until it's not just on top of one of the taken ones. */
struct place_box places_beside(struct place_box box, const struct place_box *taken,
	int nr_taken, int step, struct place_box area);

/*
 * Tabs along a title bar's free part (window-tabs.c): how wide each is, and
 * which one x is in (-1: none, the part that moves the whole group).
 */
int tabs_width(int free_width, int nr_tabs);
int tabs_index(int free_width, int nr_tabs, int x);

#endif /* FIREBOX_WINDOW_PLACES_H */
