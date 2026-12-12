// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox (Hearth's compositor, based on labwc): ext-background-effect-v1.
 *
 * A surface that asks for blur gets a SceneFX blur node just below its own picture in the scene, the size of the
 * region it asked for, masked by the surface's own pixels (so a rounded glass panel gets a rounded blur, never a
 * square one). SceneFX redraws it only where something changed; nothing runs at rest.
 *
 * Strength 0-100 (Hearth's Settings > Personalization > Glass > Blur), from FIREBOX_BLUR or firebox.conf in labwc's
 * config folder ("blur=60"). 0 turns the effect off: Firebox advertises no blur and removes every blur node; windows
 * still draw, just without the blur behind them.
 */
#define _POSIX_C_SOURCE 200809L
#include "background-effect.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pixman.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/util/addon.h>
#include <wlr/util/log.h>
#include <scenefx/types/wlr_scene.h>
#include "common/dir.h"
#include "common/mem.h"
#include "config/rcxml.h"
#include "labwc.h"
#include "ext-background-effect-v1-protocol.h"

#define MANAGER_VERSION 1

struct effect_surface {
	struct wl_resource *resource;
	struct wlr_surface *surface;     /* NULL once the surface is gone (the object is inert) */
	struct wlr_addon addon;          /* on the surface: one effect object per surface */
	pixman_region32_t pending, current;
	bool pending_set;

	struct wlr_scene_buffer *buffer; /* the surface's own picture in the scene */
	struct wlr_scene_blur *blur;     /* the blur just below it */

	struct wl_listener commit;
	struct wl_listener map;
	struct wl_listener buffer_destroy;
	struct wl_listener blur_destroy;
	struct wl_list link;             /* effects.surfaces */
};

static struct {
	struct wl_global *global;
	struct wl_list managers;          /* manager resources, for capability changes */
	struct wl_list surfaces;          /* effect_surface.link */
	int strength;                     /* 0-100; 0 = off */
} effects;

static void update(struct effect_surface *es);

/* ---------------------------------------------------------------- strength */

static int
read_strength(void)
{
	int strength = 60;
	/* the first firebox.conf found in labwc's config folders (yours first, then the system's) */
	struct wl_list paths;
	paths_config_create(&paths, "firebox.conf");
	struct path *path;
	bool done = false;
	wl_list_for_each(path, &paths, link) {
		FILE *f = done ? NULL : fopen(path->string, "r");
		if (!f) {
			continue;
		}
		char line[256];
		while (fgets(line, sizeof(line), f)) {
			int v;
			if (sscanf(line, " blur = %d", &v) == 1) {
				strength = v;
			}
		}
		fclose(f);
		done = true;
	}
	paths_destroy(&paths);
	const char *env = getenv("FIREBOX_BLUR");
	if (env && *env) {
		strength = atoi(env);
	}
	if (strength < 0) {
		strength = 0;
	}
	if (strength > 100) {
		strength = 100;
	}
	return strength;
}

static void
apply_strength(void)
{
	if (effects.strength > 0) {
		/* a light frost at the low end, Liquid Glass's soft blur in the middle, frosted at 100 */
		int passes = 1 + effects.strength / 40;          /* 1-3 */
		int radius = 2 + effects.strength * 6 / 100;     /* 2-8 */
		wlr_scene_set_blur_num_passes(server.scene, passes);
		wlr_scene_set_blur_radius(server.scene, radius);
		wlr_log(WLR_INFO, "firebox: blur %d (passes %d, radius %d)", effects.strength, passes, radius);
	} else {
		wlr_log(WLR_INFO, "firebox: blur off");
	}
}

static uint32_t
capabilities(void)
{
	return effects.strength > 0 ? EXT_BACKGROUND_EFFECT_MANAGER_V1_CAPABILITY_BLUR : 0;
}

/* ---------------------------------------------------------------- the scene */

static struct wlr_scene_buffer *
find_buffer(struct wlr_scene_node *node, struct wlr_surface *surface)
{
	if (node->type == WLR_SCENE_NODE_BUFFER) {
		struct wlr_scene_buffer *buffer = wlr_scene_buffer_from_node(node);
		struct wlr_scene_surface *ss = wlr_scene_surface_try_from_buffer(buffer);
		return ss && ss->surface == surface ? buffer : NULL;
	}
	if (node->type == WLR_SCENE_NODE_TREE) {
		struct wlr_scene_tree *tree = wlr_scene_tree_from_node(node);
		struct wlr_scene_node *child;
		wl_list_for_each(child, &tree->children, link) {
			struct wlr_scene_buffer *found = find_buffer(child, surface);
			if (found) {
				return found;
			}
		}
	}
	return NULL;
}

static void
drop_blur(struct effect_surface *es)
{
	if (es->blur) {
		wl_list_remove(&es->blur_destroy.link);
		wl_list_init(&es->blur_destroy.link);
		struct wlr_scene_blur *blur = es->blur;
		es->blur = NULL;
		wlr_scene_node_destroy(&blur->node);
	}
}

static void
drop_buffer(struct effect_surface *es)
{
	drop_blur(es);
	if (es->buffer) {
		wl_list_remove(&es->buffer_destroy.link);
		wl_list_init(&es->buffer_destroy.link);
		es->buffer = NULL;
	}
}

static void
handle_buffer_destroy(struct wl_listener *listener, void *data)
{
	struct effect_surface *es = wl_container_of(listener, es, buffer_destroy);
	drop_buffer(es);
}

static void
handle_blur_destroy(struct wl_listener *listener, void *data)
{
	struct effect_surface *es = wl_container_of(listener, es, blur_destroy);
	wl_list_remove(&es->blur_destroy.link);
	wl_list_init(&es->blur_destroy.link);
	es->blur = NULL;   /* its tree went away with it */
}

static void
update(struct effect_surface *es)
{
	if (!es->surface || effects.strength <= 0 || !pixman_region32_not_empty(&es->current)) {
		drop_blur(es);
		return;
	}
	if (!es->buffer) {
		es->buffer = find_buffer(&server.scene->tree.node, es->surface);
		if (!es->buffer) {
			return;   /* not in the scene yet: tried again on the next commit or when it's shown */
		}
		wl_signal_add(&es->buffer->node.events.destroy, &es->buffer_destroy);
	}
	/* clipped to the surface (the protocol's rule) */
	pixman_region32_t clipped;
	pixman_region32_init(&clipped);
	pixman_region32_intersect_rect(&clipped, &es->current, 0, 0,
		es->surface->current.width, es->surface->current.height);
	pixman_box32_t *ext = pixman_region32_extents(&clipped);
	int w = ext->x2 - ext->x1, h = ext->y2 - ext->y1;
	int x = ext->x1, y = ext->y1;
	pixman_region32_fini(&clipped);
	if (w <= 0 || h <= 0) {
		drop_blur(es);
		return;
	}
	if (!es->blur) {
		es->blur = wlr_scene_blur_create(es->buffer->node.parent, w, h);
		if (!es->blur) {
			return;
		}
		wl_signal_add(&es->blur->node.events.destroy, &es->blur_destroy);
		/* the surface's own pixels shape it: a rounded panel gets a rounded blur */
		wlr_scene_blur_set_transparency_mask_source(es->blur, es->buffer);
	}
	wlr_scene_blur_set_size(es->blur, w, h);
	wlr_scene_node_set_position(&es->blur->node, es->buffer->node.x + x, es->buffer->node.y + y);
	wlr_scene_node_place_below(&es->blur->node, &es->buffer->node);
	wlr_scene_node_set_enabled(&es->blur->node, es->buffer->node.enabled);
}

/* ---------------------------------------------------------------- the surface object */

static void
handle_commit(struct wl_listener *listener, void *data)
{
	struct effect_surface *es = wl_container_of(listener, es, commit);
	if (es->pending_set) {
		pixman_region32_copy(&es->current, &es->pending);
		es->pending_set = false;
	}
	update(es);
}

static void
handle_map(struct wl_listener *listener, void *data)
{
	struct effect_surface *es = wl_container_of(listener, es, map);
	update(es);
}

static void
surface_gone(struct effect_surface *es)
{
	if (!es->surface) {
		return;
	}
	drop_buffer(es);
	wl_list_remove(&es->commit.link);
	wl_list_remove(&es->map.link);
	wlr_addon_finish(&es->addon);
	es->surface = NULL;
}

static void
addon_destroy(struct wlr_addon *addon)
{
	struct effect_surface *es = wl_container_of(addon, es, addon);
	surface_gone(es);   /* the surface was destroyed: the object stays, inert */
}

static const struct wlr_addon_interface addon_impl = {
	.name = "firebox_background_effect",
	.destroy = addon_destroy,
};

static void
surface_handle_destroy(struct wl_client *client, struct wl_resource *resource)
{
	wl_resource_destroy(resource);
}

static void
surface_handle_set_blur_region(struct wl_client *client, struct wl_resource *resource,
		struct wl_resource *region_resource)
{
	struct effect_surface *es = wl_resource_get_user_data(resource);
	if (!es->surface) {
		wl_resource_post_error(resource, EXT_BACKGROUND_EFFECT_SURFACE_V1_ERROR_SURFACE_DESTROYED,
			"the surface was destroyed");
		return;
	}
	pixman_region32_clear(&es->pending);
	if (region_resource) {
		const pixman_region32_t *region = wlr_region_from_resource(region_resource);
		pixman_region32_copy(&es->pending, region);
	}
	es->pending_set = true;
}

static const struct ext_background_effect_surface_v1_interface surface_impl = {
	.destroy = surface_handle_destroy,
	.set_blur_region = surface_handle_set_blur_region,
};

static void
surface_resource_destroy(struct wl_resource *resource)
{
	struct effect_surface *es = wl_resource_get_user_data(resource);
	/* "effect regions are removed on the next commit": nothing else will commit for it, so now */
	surface_gone(es);
	pixman_region32_fini(&es->pending);
	pixman_region32_fini(&es->current);
	wl_list_remove(&es->link);
	free(es);
}

/* ---------------------------------------------------------------- the manager */

static void
manager_handle_destroy(struct wl_client *client, struct wl_resource *resource)
{
	wl_resource_destroy(resource);
}

static void
manager_handle_get(struct wl_client *client, struct wl_resource *resource, uint32_t id,
		struct wl_resource *surface_resource)
{
	struct wlr_surface *surface = wlr_surface_from_resource(surface_resource);
	if (wlr_addon_find(&surface->addons, NULL, &addon_impl)) {
		wl_resource_post_error(resource, EXT_BACKGROUND_EFFECT_MANAGER_V1_ERROR_BACKGROUND_EFFECT_EXISTS,
			"this surface already has a background effect");
		return;
	}
	struct effect_surface *es = znew(*es);
	es->resource = wl_resource_create(client, &ext_background_effect_surface_v1_interface,
		wl_resource_get_version(resource), id);
	if (!es->resource) {
		free(es);
		wl_client_post_no_memory(client);
		return;
	}
	es->surface = surface;
	pixman_region32_init(&es->pending);
	pixman_region32_init(&es->current);
	wl_list_init(&es->buffer_destroy.link);
	wl_list_init(&es->blur_destroy.link);
	es->buffer_destroy.notify = handle_buffer_destroy;
	es->blur_destroy.notify = handle_blur_destroy;
	wlr_addon_init(&es->addon, &surface->addons, NULL, &addon_impl);
	es->commit.notify = handle_commit;
	wl_signal_add(&surface->events.commit, &es->commit);
	es->map.notify = handle_map;
	wl_signal_add(&surface->events.map, &es->map);
	wl_list_insert(&effects.surfaces, &es->link);
	wl_resource_set_implementation(es->resource, &surface_impl, es, surface_resource_destroy);
}

static const struct ext_background_effect_manager_v1_interface manager_impl = {
	.destroy = manager_handle_destroy,
	.get_background_effect = manager_handle_get,
};

static void
manager_resource_destroy(struct wl_resource *resource)
{
	wl_list_remove(wl_resource_get_link(resource));
}

static void
manager_bind(struct wl_client *client, void *data, uint32_t version, uint32_t id)
{
	struct wl_resource *resource = wl_resource_create(client,
		&ext_background_effect_manager_v1_interface, version, id);
	if (!resource) {
		wl_client_post_no_memory(client);
		return;
	}
	wl_resource_set_implementation(resource, &manager_impl, NULL, manager_resource_destroy);
	wl_list_insert(&effects.managers, wl_resource_get_link(resource));
	ext_background_effect_manager_v1_send_capabilities(resource, capabilities());
}

void
background_effect_init(void)
{
	wl_list_init(&effects.managers);
	wl_list_init(&effects.surfaces);
	effects.strength = read_strength();
	apply_strength();
	effects.global = wl_global_create(server.wl_display, &ext_background_effect_manager_v1_interface,
		MANAGER_VERSION, NULL, manager_bind);
	if (!effects.global) {
		wlr_log(WLR_ERROR, "firebox: couldn't offer ext-background-effect-v1 (windows draw without blur)");
	}
}

void
background_effect_reconfigure(void)
{
	if (!effects.global) {
		return;
	}
	int before = effects.strength;
	effects.strength = read_strength();
	if (effects.strength == before) {
		return;
	}
	apply_strength();
	if ((before > 0) != (effects.strength > 0)) {
		struct wl_resource *resource;
		wl_resource_for_each(resource, &effects.managers) {
			ext_background_effect_manager_v1_send_capabilities(resource, capabilities());
		}
	}
	struct effect_surface *es;
	wl_list_for_each(es, &effects.surfaces, link) {
		update(es);
	}
}

void
background_effect_finish(void)
{
	if (effects.global) {
		wl_global_destroy(effects.global);
		effects.global = NULL;
	}
}
