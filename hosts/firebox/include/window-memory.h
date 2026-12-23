/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox (Hearth's compositor, based on labwc): windows come back where they
 * were. See window-memory.c. While "Remember where windows were" is off, every
 * one of these does nothing.
 */
#ifndef FIREBOX_WINDOW_MEMORY_H
#define FIREBOX_WINDOW_MEMORY_H

#include <stdbool.h>
#include "window-places.h"

struct output;
struct view;

void window_memory_init(void);
/* firebox --reconfigure: the settings again, and "Forget saved places" */
void window_memory_reconfigure(void);
/* Firebox is ending, with the windows still there: the last save */
void window_memory_finish(void);

/*
 * A new window that's about to be sized and placed for the first time: puts it
 * where its app's window was. False: there's nothing to go by, place it as usual.
 */
bool window_memory_restore(struct view *view);
/* The new window has its title bar now: keep all of it on the screen */
void window_memory_mapped(struct view *view);
/* It came back on another desktop while apps are reopened: don't go there */
bool window_memory_quiet(struct view *view);
/* The window is closing */
void window_memory_closed(struct view *view);
/* The window was moved, sized, snapped or sent somewhere: saved a little later */
void window_memory_changed(struct view *view);
void window_memory_view_destroy(struct view *view);

/* The screens changed: which screen is on which connector */
void window_memory_screens_changed(void);
/* The screen that was on a connector that's gone, on the connector it's on now (a dock), or NULL */
struct output *window_memory_same_screen(const char *connector);

/* For session-management.c */
struct places *window_memory_places(void);   /* NULL: off */
void window_memory_save_soon(void);
bool window_memory_place_of(struct view *view, struct place *place);

/* ~/.config/nimbus/windows.json (Settings › Windows & desktops) */
struct window_settings {
	bool remember;       /* rememberPlaces */
	bool desktop;        /* placesDesktop: an app opens on the desktop it was on */
	bool tabs;           /* groupTabs */
};
const struct window_settings *window_settings(void);

#endif /* FIREBOX_WINDOW_MEMORY_H */
