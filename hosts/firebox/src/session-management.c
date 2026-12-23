// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox: xdg-session-management-v1 (wayland-protocols, staging; the XML in
 * protocols/ keeps its own MIT license). An app gets a session with an id of
 * ours that it stores, names its windows in it, and after it or the PC started
 * again asks for each window by that name; it opens where it was.
 *
 * The places are in window-memory.c's list, so "Remember where windows were"
 * and "Forget saved places" are for these too. An app's own name for a window
 * could hold a document's name, so only a number made from it is saved.
 */
#define _POSIX_C_SOURCE 200809L
#include "session-management.h"
#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/random.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>
#include "common/mem.h"
#include "labwc.h"
#include "view.h"
#include "window-memory.h"
#include "xdg-session-management-v1-protocol.h"

#define SESSION_VERSION 1

struct session {
	struct wl_resource *resource;
	struct wl_client *client;
	char *id;
	bool recover;                /* not a plain launch */
	struct wl_list windows;      /* session_window.link */
	struct wl_list link;         /* sessions */
};

struct session_window {
	struct session *session;
	struct wl_resource *resource;       /* NULL once the app let go of it: still in the session */
	struct wlr_xdg_toplevel *toplevel;
	char *name;                         /* places_hidden_name() */
	bool wants_restore;
	struct wl_listener toplevel_destroy;
	struct wl_list link;
};

static struct wl_global *global;
static struct wl_list sessions;

static void
window_free(struct session_window *window)
{
	if (window->resource) {
		wl_resource_set_user_data(window->resource, NULL);   /* inert */
	}
	wl_list_remove(&window->toplevel_destroy.link);
	wl_list_remove(&window->link);
	free(window->name);
	free(window);
}

static void
session_free(struct session *session)
{
	struct session_window *window, *next;
	wl_list_for_each_safe(window, next, &session->windows, link) {
		window_free(window);
	}
	wl_resource_set_user_data(session->resource, NULL);   /* inert */
	wl_list_remove(&session->link);
	free(session->id);
	free(session);
}

static struct view *
view_of(struct session_window *window)
{
	return window->toplevel->base->data;
}

static struct session_window *
window_named(struct session *session, const char *name)
{
	struct session_window *window;
	wl_list_for_each(window, &session->windows, link) {
		if (!strcmp(window->name, name)) {
			return window;
		}
	}
	return NULL;
}

static void
save_window(struct session_window *window, struct places *places, int64_t when)
{
	struct view *view = view_of(window);
	struct place place;
	if (!view || !window_memory_place_of(view, &place)) {
		return;
	}
	place.kind = PLACE_SESSION;
	place.owner = window->session->id;
	place.key = window->name;
	place.when = when;
	places_put(places, &place);
}

/* The session itself on the list, so that its id is known next time */
static void
save_session(struct session *session, struct places *places, int64_t when)
{
	places_put(places, &(struct place){
		.kind = PLACE_SESSION, .owner = session->id, .key = (char *)"", .when = when });
}

/* ---------------------------------------------------------------- a window in a session */

static void
window_handle_destroy(struct wl_client *client, struct wl_resource *resource)
{
	wl_resource_destroy(resource);
}

static void
window_handle_rename(struct wl_client *client, struct wl_resource *resource,
		const char *name)
{
	struct session_window *window = wl_resource_get_user_data(resource);
	if (!window) {
		return;
	}
	if (!g_utf8_validate(name, -1, NULL)) {
		wl_resource_post_error(window->session->resource,
			XDG_SESSION_V1_ERROR_INVALID_NAME, "the name isn't UTF-8");
		return;
	}
	struct places *places = window_memory_places();
	char *hidden = places_hidden_name(name);
	if (!strcmp(hidden, window->name)) {
		free(hidden);
		return;
	}
	if (window_named(window->session, hidden) || (places
			&& places_get(places, PLACE_SESSION, window->session->id, hidden))) {
		free(hidden);
		wl_resource_post_error(window->session->resource,
			XDG_SESSION_V1_ERROR_NAME_IN_USE, "that name is in use");
		return;
	}
	if (places) {
		struct place *old = places_get(places, PLACE_SESSION,
			window->session->id, window->name);
		if (old) {
			free(old->key);
			old->key = xstrdup(hidden);
		}
		window_memory_save_soon();
	}
	free(window->name);
	window->name = hidden;
}

static const struct xdg_toplevel_session_v1_interface window_impl = {
	.destroy = window_handle_destroy,
	.rename = window_handle_rename,
};

static void
window_resource_destroy(struct wl_resource *resource)
{
	struct session_window *window = wl_resource_get_user_data(resource);
	if (window) {
		window->resource = NULL;
	}
}

static void
handle_toplevel_destroy(struct wl_listener *listener, void *data)
{
	struct session_window *window = wl_container_of(listener, window, toplevel_destroy);
	window_free(window);
}

/* ---------------------------------------------------------------- a session */

static void
session_handle_destroy(struct wl_client *client, struct wl_resource *resource)
{
	wl_resource_destroy(resource);
}

static void
session_handle_remove(struct wl_client *client, struct wl_resource *resource)
{
	struct session *session = wl_resource_get_user_data(resource);
	struct places *places = window_memory_places();
	if (session) {
		char *id = xstrdup(session->id);
		session_free(session);
		if (places) {
			places_remove(places, PLACE_SESSION, id, NULL);
			window_memory_save_soon();
		}
		free(id);
	}
	wl_resource_destroy(resource);
}

static bool
in_a_session(struct wlr_xdg_toplevel *toplevel)
{
	struct session *session;
	struct session_window *window;
	wl_list_for_each(session, &sessions, link) {
		wl_list_for_each(window, &session->windows, link) {
			if (window->toplevel == toplevel) {
				return true;
			}
		}
	}
	return false;
}

static void
add_window(struct wl_client *client, struct wl_resource *resource, uint32_t id,
		struct wl_resource *toplevel_resource, const char *name, bool restore)
{
	struct session *session = wl_resource_get_user_data(resource);
	struct wlr_xdg_toplevel *toplevel =
		wlr_xdg_toplevel_from_resource(toplevel_resource);

	if (!g_utf8_validate(name, -1, NULL)) {
		wl_resource_post_error(resource, XDG_SESSION_V1_ERROR_INVALID_NAME,
			"the name isn't UTF-8");
		return;
	}
	if (restore && toplevel && (toplevel->base->initialized
			|| toplevel->base->surface->mapped)) {
		wl_resource_post_error(resource, XDG_SESSION_V1_ERROR_ALREADY_MAPPED,
			"a window is restored before its first commit");
		return;
	}
	if (toplevel && in_a_session(toplevel)) {
		wl_resource_post_error(resource, XDG_SESSION_V1_ERROR_ALREADY_ADDED,
			"the window is in a session already");
		return;
	}

	char *hidden = places_hidden_name(name);
	struct places *places = window_memory_places();
	if (session && (window_named(session, hidden) || (!restore && places
			&& places_get(places, PLACE_SESSION, session->id, hidden)))) {
		free(hidden);
		wl_resource_post_error(resource, XDG_SESSION_V1_ERROR_NAME_IN_USE,
			"that name is in use");
		return;
	}

	struct wl_resource *window_resource = wl_resource_create(client,
		&xdg_toplevel_session_v1_interface, wl_resource_get_version(resource), id);
	if (!window_resource) {
		free(hidden);
		wl_client_post_no_memory(client);
		return;
	}
	struct session_window *window = NULL;
	if (session && toplevel) {
		window = znew(*window);
		window->session = session;
		window->resource = window_resource;
		window->toplevel = toplevel;
		window->name = hidden;
		window->wants_restore = restore;
		window->toplevel_destroy.notify = handle_toplevel_destroy;
		wl_signal_add(&toplevel->events.destroy, &window->toplevel_destroy);
		wl_list_insert(&session->windows, &window->link);
		window_memory_save_soon();
	} else {
		free(hidden);
	}
	wl_resource_set_implementation(window_resource, &window_impl, window,
		window_resource_destroy);
}

static void
session_handle_add_toplevel(struct wl_client *client, struct wl_resource *resource,
		uint32_t id, struct wl_resource *toplevel, const char *name)
{
	add_window(client, resource, id, toplevel, name, /*restore*/ false);
}

static void
session_handle_restore_toplevel(struct wl_client *client, struct wl_resource *resource,
		uint32_t id, struct wl_resource *toplevel, const char *name)
{
	add_window(client, resource, id, toplevel, name, /*restore*/ true);
}

static void
session_handle_remove_toplevel(struct wl_client *client, struct wl_resource *resource,
		const char *name)
{
	struct session *session = wl_resource_get_user_data(resource);
	if (!session) {
		return;
	}
	char *hidden = places_hidden_name(name);
	struct session_window *window = window_named(session, hidden);
	if (window) {
		window_free(window);
	}
	struct places *places = window_memory_places();
	if (places) {
		places_remove(places, PLACE_SESSION, session->id, hidden);
		window_memory_save_soon();
	}
	free(hidden);
}

static const struct xdg_session_v1_interface session_impl = {
	.destroy = session_handle_destroy,
	.remove = session_handle_remove,
	.add_toplevel = session_handle_add_toplevel,
	.restore_toplevel = session_handle_restore_toplevel,
	.remove_toplevel = session_handle_remove_toplevel,
};

static void
session_resource_destroy(struct wl_resource *resource)
{
	struct session *session = wl_resource_get_user_data(resource);
	if (session) {
		session_free(session);
	}
}

/* ---------------------------------------------------------------- the manager */

static void
manager_handle_destroy(struct wl_client *client, struct wl_resource *resource)
{
	wl_resource_destroy(resource);
}

static char *
new_id(void)
{
	unsigned char bytes[16];
	if (getrandom(bytes, sizeof(bytes), GRND_NONBLOCK) != sizeof(bytes)) {
		return NULL;
	}
	char *id = xzalloc(2 * sizeof(bytes) + 1);
	for (size_t i = 0; i < sizeof(bytes); i++) {
		snprintf(id + 2 * i, 3, "%02x", bytes[i]);
	}
	return id;
}

static void
manager_handle_get_session(struct wl_client *client, struct wl_resource *resource,
		uint32_t new, uint32_t reason, const char *id)
{
	if (reason < XDG_SESSION_MANAGER_V1_REASON_LAUNCH
			|| reason > XDG_SESSION_MANAGER_V1_REASON_SESSION_RESTORE) {
		wl_resource_post_error(resource, XDG_SESSION_MANAGER_V1_ERROR_INVALID_REASON,
			"there's no reason %u", reason);
		return;
	}
	if (id && !g_utf8_validate(id, -1, NULL)) {
		wl_resource_post_error(resource,
			XDG_SESSION_MANAGER_V1_ERROR_INVALID_SESSION_ID, "the id isn't UTF-8");
		return;
	}
	struct places *places = window_memory_places();
	bool known = id && places && places_get(places, PLACE_SESSION, id, "");
	struct session *other, *in_use = NULL;
	wl_list_for_each(other, &sessions, link) {
		if (id && !strcmp(other->id, id)) {
			in_use = other;
		}
	}
	if (in_use && in_use->client == client) {
		wl_resource_post_error(resource, XDG_SESSION_MANAGER_V1_ERROR_IN_USE,
			"the session is in use");
		return;
	}

	char *use = known || in_use ? xstrdup(id) : new_id();
	struct wl_resource *session_resource = use ? wl_resource_create(client,
		&xdg_session_v1_interface, wl_resource_get_version(resource), new) : NULL;
	if (!session_resource) {
		free(use);
		wl_client_post_no_memory(client);
		return;
	}
	if (in_use) {
		/* its windows are where they are now */
		if (places) {
			struct session_window *window;
			wl_list_for_each(window, &in_use->windows, link) {
				if (view_of(window) && view_of(window)->mapped) {
					save_window(window, places, 0);
				}
			}
		}
		xdg_session_v1_send_replaced(in_use->resource);
		session_free(in_use);
	}

	struct session *session = znew(*session);
	session->resource = session_resource;
	session->client = client;
	session->id = use;
	session->recover = reason != XDG_SESSION_MANAGER_V1_REASON_LAUNCH;
	wl_list_init(&session->windows);
	wl_list_insert(&sessions, &session->link);
	wl_resource_set_implementation(session_resource, &session_impl, session,
		session_resource_destroy);
	if (known || in_use) {
		xdg_session_v1_send_restored(session_resource);
	} else {
		xdg_session_v1_send_created(session_resource, session->id);
	}
	window_memory_save_soon();
}

static const struct xdg_session_manager_v1_interface manager_impl = {
	.destroy = manager_handle_destroy,
	.get_session = manager_handle_get_session,
};

static void
handle_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id)
{
	struct wl_resource *resource = wl_resource_create(client,
		&xdg_session_manager_v1_interface, version, id);
	if (!resource) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(resource, &manager_impl, NULL, NULL);
}

/* ---------------------------------------------------------------- for window-memory.c */

struct place *
xdg_session_restore(struct view *view, struct places *places, bool *recover)
{
	struct session *session;
	struct session_window *window;
	wl_list_for_each(session, &sessions, link) {
		wl_list_for_each(window, &session->windows, link) {
			if (view_of(window) != view || !window->wants_restore) {
				continue;
			}
			window->wants_restore = false;
			struct place *place = places_get(places, PLACE_SESSION,
				session->id, window->name);
			if (!place) {
				return NULL;
			}
			if (window->resource) {
				xdg_toplevel_session_v1_send_restored(window->resource);
			}
			*recover = session->recover;
			return place;
		}
	}
	return NULL;
}

void
xdg_sessions_save(struct places *places, int64_t when)
{
	struct session *session;
	struct session_window *window;
	wl_list_for_each(session, &sessions, link) {
		save_session(session, places, when);
		wl_list_for_each(window, &session->windows, link) {
			if (view_of(window) && view_of(window)->mapped) {
				save_window(window, places, when);
			}
		}
	}
}

void
xdg_session_closed(struct view *view, struct places *places, int64_t when)
{
	struct session *session;
	struct session_window *window;
	wl_list_for_each(session, &sessions, link) {
		wl_list_for_each(window, &session->windows, link) {
			if (view_of(window) == view) {
				save_session(session, places, when);
				save_window(window, places, when);
				return;
			}
		}
	}
}

void
xdg_sessions_init(void)
{
	wl_list_init(&sessions);
	global = wl_global_create(server.wl_display, &xdg_session_manager_v1_interface,
		SESSION_VERSION, NULL, handle_bind);
	if (!global) {
		wlr_log(WLR_ERROR, "firebox: no session management");
	}
}

void
xdg_sessions_finish(void)
{
	/* sessions go with their clients */
	if (global) {
		wl_global_destroy(global);
		global = NULL;
	}
}
