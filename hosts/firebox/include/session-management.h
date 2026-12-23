/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox: xdg-session-management-v1, for apps that put their own windows back
 * (each window by a name of the app's own). See session-management.c. Used only
 * by window-memory.c, which keeps the places.
 */
#ifndef FIREBOX_SESSION_MANAGEMENT_H
#define FIREBOX_SESSION_MANAGEMENT_H

#include <stdbool.h>
#include <stdint.h>

struct place;
struct places;
struct view;

void xdg_sessions_init(void);
void xdg_sessions_finish(void);

/*
 * The place of a new window that its app asked to have restored (and tells the
 * app it is), or NULL. recover: the app is coming back after a restart, so its
 * window goes to its desktop without taking you there.
 */
struct place *xdg_session_restore(struct view *view, struct places *places,
	bool *recover);

/* Notes where every window in a session is; or the one that's closing */
void xdg_sessions_save(struct places *places, int64_t when);
void xdg_session_closed(struct view *view, struct places *places, int64_t when);

#endif /* FIREBOX_SESSION_MANAGEMENT_H */
