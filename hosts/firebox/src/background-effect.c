// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox (Hearth's compositor, based on labwc): ext-background-effect-v1.
 *
 * A surface that asks for blur gets SceneFX blur just below its own picture in the scene: one blur per shape in the
 * region it asked for, each with that shape's own rounded corners (read from the region), so a rounded glass panel
 * gets a rounded blur, never a square one. SceneFX redraws it only where something changed; nothing runs at rest.
 *
 * Strength 0-100 (Hearth's Settings > Personalization > Glass > Blur), from FIREBOX_BLUR or firebox.conf in labwc's
 * config folder ("blur=60"). 0 turns the effect off: Firebox advertises no blur and removes every blur node; windows
 * still draw, just without the blur behind them.
 */
#define _POSIX_C_SOURCE 200809L
#include "background-effect.h"
#include <assert.h>
#include <drm_fourcc.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pixman.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_buffer.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/util/addon.h>
#include <wlr/util/log.h>
#include <scenefx/types/wlr_scene.h>
#include "common/dir.h"
#include "common/macros.h"
#include "common/mem.h"
#include "config/rcxml.h"
#include "labwc.h"
#include "view.h"
#include "ext-background-effect-v1-protocol.h"

#define MANAGER_VERSION 1

struct effect_surface {
	struct wl_resource *resource;
	struct wlr_surface *surface;     /* NULL once the surface is gone (the object is inert) */
	struct wlr_addon addon;          /* on the surface: one effect object per surface */
	pixman_region32_t pending, current;
	bool pending_set;

	struct wlr_scene_buffer *buffer; /* the surface's own picture in the scene */
	struct wlr_scene_tree *blur;     /* just below it: one rounded blur per shape in the region */
	bool shapes_dirty;               /* the region changed: its shapes are worked out again */

	struct wl_listener commit;
	struct wl_listener map;
	struct wl_listener buffer_destroy;
	struct wl_listener blur_destroy;
	struct wl_list link;             /* effects.surfaces */

	bool square;                     /* maximized, tiled or full screen: no round corners (background_effect_round) */
	bool automatic;                  /* Hearth's own app window, blurred without asking (background_effect_auto) */
	int auto_w, auto_h, auto_r;      /* the rounded shape it was given last */
	bool auto_alpha;                 /* its picture was see-through when last told (see_through) */
};

static struct {
	struct wl_global *global;
	struct wl_list managers;          /* manager resources, for capability changes */
	struct wl_list surfaces;          /* effect_surface.link */
	int strength;                     /* 0-100; 0 = off */
	bool light;                       /* the light blur (one pass) */
	char apps[64];                    /* app ids starting with this get the automatic glass ("" = none) */
	int window_radius;                /* their windows' corner */
} effects;

static void update(struct effect_surface *es);

/* ---------------------------------------------------------------- strength */

static char quality[16] = "auto";

static char apps[64] = "hearth-";
static int window_radius = 0;   /* Hearth's app windows are square, unless the desktop's theme rounds them (Mantel writes it) */

/*
 * Hearth's own frames (the owner, Dec 12, 2026: "need to remove the ugly border"): windows with this app id bring
 * their own top row with Minimize, Maximize and Close (Mantel's WindowChrome.qml), so Firebox draws no title bar or
 * border for them. Only when Mantel says so (firebox.conf "own_frames = org.quickshell", FireboxLink.qml): an older
 * Mantel without its own buttons keeps Firebox's title bar. "" = every window gets Firebox's title bar.
 */
static char own_frames[64] = "";

static void
read_line(const char *line, int *strength)
{
	int v;
	char q[64];
	if (sscanf(line, " blur = %d", &v) == 1) {
		*strength = v;
	} else if (sscanf(line, " quality = %15[a-z]", q) == 1) {
		snprintf(quality, sizeof(quality), "%s", q);
	} else if (sscanf(line, " window_radius = %d", &v) == 1) {
		window_radius = v < 0 ? 0 : v > 64 ? 64 : v;
	} else if (sscanf(line, " own_frames = %63[a-zA-Z0-9._-]", q) == 1) {
		snprintf(own_frames, sizeof(own_frames), "%s", q);
	} else if (sscanf(line, " apps = %63[a-z0-9._-]", q) == 1) {
		snprintf(apps, sizeof(apps), "%s", q);
	} else {
		/* "apps=" with nothing after it: no automatic glass for any app */
		const char *p = line + strspn(line, " \t");
		if (!strncmp(p, "apps", 4)) {
			p += 4 + strspn(p + 4, " \t");
			if (*p == '=' && p[1 + strspn(p + 1, " \t\r\n")] == '\0') {
				apps[0] = '\0';
			}
		}
	}
}

static int
read_strength(void)
{
	int strength = 25;   /* the same as Mantel's Glass › Blur default */
	snprintf(quality, sizeof(quality), "auto");
	snprintf(apps, sizeof(apps), "hearth-");
	own_frames[0] = '\0';
	window_radius = 0;
	/*
	 * Hearth's (Mantel writes it from Settings > Personalization > Glass > Blur: ~/.config/hearth/firebox.conf), else
	 * the first firebox.conf in labwc's config folders
	 */
	struct wl_list paths;
	paths_config_create(&paths, "firebox.conf");
	struct path *path;
	bool done = false;
	char hearth[4096];
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(hearth, sizeof(hearth), "%s/hearth/firebox.conf", xdg);
	} else {
		snprintf(hearth, sizeof(hearth), "%s/.config/hearth/firebox.conf", home ? home : "");
	}
	FILE *hf = fopen(hearth, "r");
	if (hf) {
		char line[256];
		while (fgets(line, sizeof(line), hf)) {
			read_line(line, &strength);
		}
		fclose(hf);
		done = true;
	}
	wl_list_for_each(path, &paths, link) {
		FILE *f = done ? NULL : fopen(path->string, "r");
		if (!f) {
			continue;
		}
		char line[256];
		while (fgets(line, sizeof(line), f)) {
			read_line(line, &strength);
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
	const char *qenv = getenv("FIREBOX_QUALITY");
	if (qenv && *qenv) {
		snprintf(quality, sizeof(quality), "%s", qenv);
	}
	const char *weak = getenv("FIREBOX_LIGHT_AUTO");
	effects.light = !strcmp(quality, "light")
		|| (strcmp(quality, "full") && weak && !strcmp(weak, "1"));
	const char *aenv = getenv("FIREBOX_APPS");
	snprintf(effects.apps, sizeof(effects.apps), "%s", aenv ? aenv : apps);
	effects.window_radius = window_radius;
	return strength;
}

static void
apply_strength(void)
{
	if (effects.strength > 0) {
		/* a light frost at the low end, Liquid Glass's soft blur in the middle, frosted at 100 */
		int passes = 1 + effects.strength / 40;          /* 1-3 */
		int radius = 2 + effects.strength * 6 / 100;     /* 2-8 */
		if (effects.light) {
			/* weaker graphics: one pass, a smaller radius (dual Kawase's cost grows with each pass) */
			passes = 1;
			radius = 2 + effects.strength * 3 / 100;     /* 2-5 */
		}
		wlr_scene_set_blur_num_passes(server.scene, passes);
		wlr_scene_set_blur_radius(server.scene, radius);
		/*
		 * No noise, brightness, contrast or saturation pass: Mantel's glass draws its own veil and tint on top, and
		 * that pass is one more full-size draw of everything blurred, every frame (red flag 19)
		 */
		wlr_scene_set_blur_noise(server.scene, 0.0f);
		wlr_scene_set_blur_brightness(server.scene, 1.0f);
		wlr_scene_set_blur_contrast(server.scene, 1.0f);
		wlr_scene_set_blur_saturation(server.scene, 1.0f);
		wlr_log(WLR_INFO, "firebox: blur %d (%s: passes %d, radius %d)", effects.strength,
			effects.light ? "light" : "full", passes, radius);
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
		struct wlr_scene_tree *blur = es->blur;
		es->blur = NULL;
		wlr_scene_node_destroy(&blur->node);
	}
	es->shapes_dirty = true;
}

/*
 * The region's separate shapes (a bar's islands, a card and its pill), each a rounded rectangle: its box and its
 * corner radius, read from the region itself (a rounded rectangle's top rows are narrower than it: as many rows as
 * its radius). Each gets its own blur node with that radius, so the blur has the glass's own rounded shape.
 */
static int
find_root(int *parent, int i)
{
	while (parent[i] != i) {
		parent[i] = parent[parent[i]];
		i = parent[i];
	}
	return i;
}

static void
build_shapes(struct effect_surface *es, pixman_region32_t *region)
{
	int n = 0;
	pixman_box32_t *r = pixman_region32_rectangles(region, &n);
	if (n <= 0) {
		return;
	}
	int *parent = calloc(n, sizeof(int));
	if (!parent) {
		return;
	}
	for (int i = 0; i < n; i++) {
		parent[i] = i;
	}
	for (int i = 0; i < n; i++) {
		for (int j = i + 1; j < n; j++) {
			if (r[j].y1 > r[i].y2) {
				break;   /* rectangles come top to bottom: nothing further down can touch r[i] */
			}
			if (r[i].x1 <= r[j].x2 && r[j].x1 <= r[i].x2) {
				int a = find_root(parent, i), b = find_root(parent, j);
				if (a != b) {
					parent[b] = a;
				}
			}
		}
	}
	for (int i = 0; i < n; i++) {
		if (find_root(parent, i) != i) {
			continue;
		}
		/* shape i: its box */
		pixman_box32_t box = r[i];
		for (int j = 0; j < n; j++) {
			if (find_root(parent, j) == i) {
				box.x1 = r[j].x1 < box.x1 ? r[j].x1 : box.x1;
				box.y1 = r[j].y1 < box.y1 ? r[j].y1 : box.y1;
				box.x2 = r[j].x2 > box.x2 ? r[j].x2 : box.x2;
				box.y2 = r[j].y2 > box.y2 ? r[j].y2 : box.y2;
			}
		}
		/* its radius: the rows at the top narrower than the box */
		int radius = 0, y = box.y1;
		while (y < box.y2) {
			int lo = box.x2, hi = box.x1, y2 = box.y2;
			for (int j = 0; j < n; j++) {
				if (find_root(parent, j) == i && r[j].y1 <= y && r[j].y2 > y) {
					lo = r[j].x1 < lo ? r[j].x1 : lo;
					hi = r[j].x2 > hi ? r[j].x2 : hi;
					y2 = r[j].y2 < y2 ? r[j].y2 : y2;
				}
			}
			if (lo <= box.x1 && hi >= box.x2) {
				break;
			}
			radius += y2 - y;
			y = y2;
		}
		int w = box.x2 - box.x1, h = box.y2 - box.y1;
		if (radius * 2 > w) {
			radius = w / 2;
		}
		if (radius * 2 > h) {
			radius = h / 2;
		}
		struct wlr_scene_blur *blur = wlr_scene_blur_create(es->blur, w, h);
		if (blur) {
			wlr_scene_blur_set_corner_radius(blur, radius);
			wlr_scene_node_set_position(&blur->node, box.x1, box.y1);
		}
	}
	free(parent);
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
	if (!es->blur) {
		es->blur = wlr_scene_tree_create(es->buffer->node.parent);
		if (!es->blur) {
			return;
		}
		wl_signal_add(&es->blur->node.events.destroy, &es->blur_destroy);
		es->shapes_dirty = true;
	}
	if (es->shapes_dirty) {
		struct wlr_scene_node *child, *tmp;
		wl_list_for_each_safe(child, tmp, &es->blur->children, link) {
			wlr_scene_node_destroy(child);
		}
		/* clipped to the surface (the protocol's rule) */
		pixman_region32_t clipped;
		pixman_region32_init(&clipped);
		pixman_region32_intersect_rect(&clipped, &es->current, 0, 0,
			es->surface->current.width, es->surface->current.height);
		build_shapes(es, &clipped);
		pixman_region32_fini(&clipped);
		es->shapes_dirty = false;
	}
	wlr_scene_node_set_position(&es->blur->node, es->buffer->node.x, es->buffer->node.y);
	wlr_scene_node_place_below(&es->blur->node, &es->buffer->node);
	wlr_scene_node_set_enabled(&es->blur->node, es->buffer->node.enabled);
}

/* ---------------------------------------------------------------- the surface object */

static void auto_refresh(struct effect_surface *es);

static void
handle_commit(struct wl_listener *listener, void *data)
{
	struct effect_surface *es = wl_container_of(listener, es, commit);
	if (es->automatic) {
		auto_refresh(es);
		update(es);
		return;
	}
	if (es->pending_set) {
		if (!pixman_region32_equal(&es->current, &es->pending)) {
			pixman_region32_copy(&es->current, &es->pending);
			es->shapes_dirty = true;
		}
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
	if (es->automatic) {
		/* nobody else holds it: Firebox made it itself */
		pixman_region32_fini(&es->pending);
		pixman_region32_fini(&es->current);
		wl_list_remove(&es->link);
		free(es);
	}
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

/* ---------------------------------------------------------------- Hearth's app windows, without asking */

static bool
format_has_alpha(uint32_t f)
{
	switch (f) {
	case DRM_FORMAT_ARGB8888: case DRM_FORMAT_ABGR8888: case DRM_FORMAT_RGBA8888: case DRM_FORMAT_BGRA8888:
	case DRM_FORMAT_ARGB2101010: case DRM_FORMAT_ABGR2101010: case DRM_FORMAT_RGBA1010102: case DRM_FORMAT_BGRA1010102:
	case DRM_FORMAT_ABGR16161616F: case DRM_FORMAT_ARGB16161616F: case DRM_FORMAT_ABGR16161616: case DRM_FORMAT_ARGB4444:
	case DRM_FORMAT_ABGR4444: case DRM_FORMAT_RGBA4444: case DRM_FORMAT_BGRA4444: case DRM_FORMAT_ARGB1555:
		return true;
	default:
		return false;
	}
}

/*
 * Its picture is see-through: a buffer with alpha, and no part of it said to be opaque. 1 yes, 0 no, -1 can't tell
 * now: wlroots lets go of a committed buffer once it's on the graphics card (surface->current.buffer is NULL again
 * on later commits), so the last answer is kept until a new buffer says otherwise.
 */
static int
see_through(struct wlr_surface *surface)
{
	/*
	 * An app that says part of it is opaque (a GTK window with its shadow around an opaque body) isn't a see-through
	 * window: blurring its whole surface would blur its shadow too. Hearth's see-through windows say nothing is.
	 */
	if (pixman_region32_not_empty(&surface->opaque_region)) {
		return 0;
	}
	struct wlr_buffer *buffer = surface->current.buffer;
	if (!buffer || surface->current.width <= 0 || surface->current.height <= 0) {
		return -1;
	}
	uint32_t format = 0;
	struct wlr_dmabuf_attributes dmabuf;
	struct wlr_shm_attributes shm;
	if (wlr_buffer_get_dmabuf(buffer, &dmabuf)) {
		format = dmabuf.format;
	} else if (wlr_buffer_get_shm(buffer, &shm)) {
		format = shm.format;
	} else {
		return -1;
	}
	return format_has_alpha(format) ? 1 : 0;
}

/* A w x h rounded rectangle of corner r: build_shapes reads r back as the rows at the top narrower than the box. */
static void
rounded_region(pixman_region32_t *region, int w, int h, int r)
{
	pixman_region32_clear(region);
	if (r * 2 > w) {
		r = w / 2;
	}
	if (r * 2 > h) {
		r = h / 2;
	}
	for (int y = 0; y < r; y++) {
		double dy = r - y - 0.5;
		int inset = (int)ceil(r - sqrt((double)r * r - dy * dy));
		if (inset < 1) {
			inset = 1;
		}
		pixman_region32_union_rect(region, region, inset, y, w - 2 * inset, 1);
		pixman_region32_union_rect(region, region, inset, h - 1 - y, w - 2 * inset, 1);
	}
	pixman_region32_union_rect(region, region, 0, r, w, h - 2 * r);
}

static void
auto_refresh(struct effect_surface *es)
{
	if (!es->surface) {
		return;
	}
	int st = see_through(es->surface);
	if (st >= 0) {
		es->auto_alpha = st == 1;
	}
	if (!es->auto_alpha || effects.strength <= 0) {
		if (pixman_region32_not_empty(&es->current)) {
			pixman_region32_clear(&es->current);
			es->shapes_dirty = true;
			es->auto_w = es->auto_h = 0;
		}
		return;
	}
	int w = es->surface->current.width, h = es->surface->current.height;
	int r = es->square ? 0 : effects.window_radius;
	if (w != es->auto_w || h != es->auto_h || r != es->auto_r) {
		rounded_region(&es->current, w, h, r);
		es->auto_w = w;
		es->auto_h = h;
		es->auto_r = r;
		es->shapes_dirty = true;
	}
}

bool
background_effect_own_frame(const char *app_id)
{
	return own_frames[0] && app_id && !strcmp(app_id, own_frames);
}

void
background_effect_auto(struct wlr_surface *surface, const char *app_id)
{
	if (!effects.global || !surface || !effects.apps[0] || !app_id
			|| strncmp(app_id, effects.apps, strlen(effects.apps))) {
		return;
	}
	if (wlr_addon_find(&surface->addons, NULL, &addon_impl)) {
		return;   /* already has one: the app's own, or this */
	}
	if (effects.strength <= 0 || see_through(surface) != 1) {
		return;
	}
	struct effect_surface *es = znew(*es);
	es->automatic = true;
	es->auto_alpha = true;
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
	auto_refresh(es);
	update(es);
	wlr_log(WLR_INFO, "firebox: Liquid Glass behind %s", app_id);
}

void
background_effect_round(struct wlr_surface *surface, const char *app_id, bool square)
{
	if (!surface || !effects.apps[0] || !app_id || strncmp(app_id, effects.apps, strlen(effects.apps))) {
		return;
	}
	struct wlr_addon *had = wlr_addon_find(&surface->addons, NULL, &addon_impl);
	if (had) {
		struct effect_surface *es = wl_container_of(had, es, addon);
		if (es->automatic && es->square != square) {
			es->square = square;
			auto_refresh(es);
			update(es);
		}
	}
	struct wlr_scene_buffer *buffer = find_buffer(&server.scene->tree.node, surface);
	if (!buffer) {
		return;
	}
	int r = square ? 0 : effects.window_radius;
	r = MIN(r, MIN(surface->current.width, surface->current.height) / 2);
	struct fx_corner_radii corners = corner_radii_new(r, r, r, r);
	if (fx_corner_radii_eq(buffer->corners, corners)) {
		return;
	}
	buffer->corners = corners;
	float opacity = buffer->opacity;
	buffer->opacity = -1;   /* so the whole window is drawn again (as motion.c does) */
	wlr_scene_buffer_set_opacity(buffer, opacity);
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
	struct wlr_addon *had = wlr_addon_find(&surface->addons, NULL, &addon_impl);
	if (had) {
		struct effect_surface *old = wl_container_of(had, old, addon);
		if (old->automatic) {
			addon_destroy(had);   /* the app asks for its own shape: Firebox's own glass for it goes */
			had = NULL;
		}
	}
	if (had) {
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
	bool light_before = effects.light;
	int radius_before = effects.window_radius;
	effects.strength = read_strength();
	if (effects.strength == before && effects.light == light_before && effects.window_radius == radius_before) {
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
		if (es->automatic) {
			auto_refresh(es);
		}
		update(es);
	}
	if (effects.window_radius != radius_before) {
		struct view *view;   /* the open windows too, not only at their next picture */
		wl_list_for_each(view, &server.views, link) {
			background_effect_round(view->surface, view->app_id, view->fullscreen
				|| view->maximized != VIEW_AXIS_NONE || view->tiled || view->tiled_region);
		}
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
