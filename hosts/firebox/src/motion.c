// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox (Hearth's compositor, based on labwc): window animations. See motion.h.
 *
 * How a window moves. Its real scene tree stays where labwc put it, enabled, so input, frame callbacks and the
 * surface's outputs are the real ones; its buffers are drawn with opacity 0 and its server-side frame is disabled (and
 * put back for the moment of a hit test, motion_node_at()). A ghost right below it in the scene is what is seen: one
 * scene node for each of the window's own, pointing at the same buffers, placed through the animation's box. A living
 * window's ghost is synced with it before every frame, so what the app draws meanwhile shows; a closed window's ghost
 * keeps its last picture. The end state is always the real scene, untouched: ending early is only removing the ghost.
 */
#define _POSIX_C_SOURCE 200809L
#include "motion.h"
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <time.h>
#include <wayland-server-core.h>
#include <wlr/render/pixman.h>
#include <wlr/types/wlr_alpha_modifier_v1.h>
#include <wlr/types/wlr_buffer.h>
#include <wlr/types/wlr_compositor.h>
#include <wlr/types/wlr_layer_shell_v1.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_output_layout.h>
#include <wlr/util/log.h>
#include <wlr/util/transform.h>
#include <scenefx/types/wlr_scene.h>
#include "common/macros.h"
#include "common/mem.h"
#include "common/scene-helpers.h"
#include "labwc.h"
#include "node.h"
#include "output.h"
#include "session-lock.h"
#include "ssd-internal.h"
#include "view.h"
#include "workspaces.h"

#ifndef CLAMP
#define CLAMP(v, lo, hi) ((v) < (lo) ? (lo) : (v) > (hi) ? (hi) : (v))
#endif

/* Mantel's timings (Theme.qml quick and calm, hearth_ui::motion QUICK, NORMAL and SLOW), in ms */
#define QUICK 140
#define NORMAL 180
#define SLOW 260

#define OPEN_SCALE 0.94
#define MAX_REBASES 4
/* After this many animations in a row that were too slow for this PC, none for QUIET_MS */
#define MAX_DROPS 3
#define QUIET_MS 60000

enum motion_kind {
	MOTION_OPEN,
	MOTION_CLOSE,
	MOTION_MINIMIZE,
	MOTION_RESTORE,
	MOTION_GLIDE,
	MOTION_SWITCH_IN,
	MOTION_SWITCH_OUT,
};

static const char *const kind_names[] = {
	"open", "close", "minimize", "restore", "glide", "switch-in", "switch-out",
};

/* One node of a ghost, and what it shows, relative to the window's top left corner */
struct item {
	enum wlr_scene_node_type type;
	struct wlr_scene_node *node;
	int x, y, width, height;
	float alpha;
	float color[4];
	struct fx_corner_radii corners;
	struct wlr_fbox src;            /* empty: the whole buffer */
	int buffer_width, buffer_height;
	enum wl_output_transform transform;
};

struct ghost {
	struct wlr_scene_tree *tree;    /* NULL once it's gone */
	struct item *items;
	int nr_items, alloc;
	struct wlr_box ref;             /* the window's box when it was synced */
	struct wl_listener destroy;
};

struct motion {
	struct wl_list link;            /* state.motions */
	enum motion_kind kind;
	struct view *view;              /* NULL once it's closed */
	bool frame_lent;                /* motion_node_at() has the real frame there */
	bool live;                      /* the ghost follows the view, which is hidden meanwhile */
	struct ghost now;
	struct ghost before;            /* GLIDE: the picture from before, fading out over the new size's */
	struct wlr_fbox from;
	bool from_scaled;               /* OPEN: from OPEN_SCALE around the end instead of `from` */
	struct wlr_fbox to;             /* CLOSE, MINIMIZE */
	double from_alpha;
	struct wlr_fbox end;            /* GLIDE: the end as last seen */
	int rebases;
	int64_t created, start, resized;  /* ms; start 0: at its first frame, resized 0: not yet */
	int duration;
	struct output *output;
	struct wlr_fbox shown;          /* as last drawn */
	double shown_alpha;
};

static struct {
	bool ready;                     /* between motion_init() and motion_finish() */
	bool on;
	double speed;                   /* 1 = normal, 2 = twice the time */
	bool pour;                      /* a minimized window pours into the dock (the Mac style) */
	bool software;                  /* no graphics card: no animations */
	bool force;                     /* CI: animate on a software renderer, however slow */
	double test_factor;
	FILE *trace;
	struct wl_list motions;
	struct wl_event_source *timer;
	struct wlr_scene_tree *out_tree;  /* the leaving desktop's ghosts */
	int drops;
	int64_t quiet_until;
	/* the slide between desktops: where the arriving one is, in screen widths */
	struct {
		double from;
		int dir;                /* 1: it comes from the right */
	} slide;
} state;

static int64_t
now_ms(void)
{
	struct timespec ts;
	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

/* OutCubic, as everywhere in Hearth */
static double
ease(double t)
{
	t = CLAMP(t, 0.0, 1.0);
	return 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
}

static double
mix(double a, double b, double k)
{
	return a + (b - a) * k;
}

static struct wlr_fbox
fbox(struct wlr_box box)
{
	return (struct wlr_fbox){ box.x, box.y, box.width, box.height };
}

static struct wlr_fbox
scaled(struct wlr_fbox box, double scale)
{
	return (struct wlr_fbox){
		.x = box.x + box.width * (1 - scale) / 2,
		.y = box.y + box.height * (1 - scale) / 2,
		.width = box.width * scale,
		.height = box.height * scale,
	};
}

/* ---------------------------------------------------------------- settings */

static void
trim(char *s)
{
	size_t n = strlen(s);
	while (n > 0 && strchr(" \t\r\n", s[n - 1])) {
		s[--n] = '\0';
	}
}

/*
 * A Mantel from before animations doesn't write its Reduce motion to firebox.conf: read it from Mantel's own settings,
 * so nobody who asked for less motion gets more with this Firebox.
 */
static bool
mantel_reduces_motion(void)
{
	char path[4096];
	const char *xdg = getenv("XDG_DATA_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(path, sizeof(path), "%s/nimbus/desktop.json", xdg);
	} else {
		snprintf(path, sizeof(path), "%s/.local/share/nimbus/desktop.json", home ? home : "");
	}
	FILE *f = fopen(path, "r");
	if (!f) {
		return false;
	}
	static char text[256 * 1024];
	size_t n = fread(text, 1, sizeof(text) - 1, f);
	fclose(f);
	text[n] = '\0';
	const char *p = strstr(text, "\"reduceMotion\"");
	if (!p) {
		return false;
	}
	p += strlen("\"reduceMotion\"");
	p += strspn(p, " \t\r\n:");
	return !strncmp(p, "true", 4);
}

static void
read_settings(void)
{
	state.on = true;
	state.speed = 1.0;
	state.pour = false;

	char path[4096];
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(path, sizeof(path), "%s/hearth/firebox.conf", xdg);
	} else {
		snprintf(path, sizeof(path), "%s/.config/hearth/firebox.conf", home ? home : "");
	}
	bool reduce = false, reduce_said = false;
	FILE *f = fopen(path, "r");
	if (f) {
		char line[256], value[32];
		while (fgets(line, sizeof(line), f)) {
			trim(line);
			if (sscanf(line, " animations = %31[a-z]", value) == 1) {
				if (!strcmp(value, "off")) {
					state.on = false;
				} else if (!strcmp(value, "slow")) {
					state.speed = 1.6;
				} else if (!strcmp(value, "fast")) {
					state.speed = 0.6;
				}
				/* anything else is normal */
			} else if (sscanf(line, " minimize = %31[a-z]", value) == 1) {
				state.pour = !strcmp(value, "pour");
			} else if (sscanf(line, " reduce_motion = %31[0-9a-z]", value) == 1) {
				reduce_said = true;
				reduce = !strcmp(value, "1") || !strcmp(value, "on") || !strcmp(value, "true");
			}
		}
		fclose(f);
	}
	if (!reduce_said) {
		reduce = mantel_reduces_motion();
	}
	if (reduce) {
		state.on = false;
	}
	wlr_log(WLR_INFO, "firebox: animations %s%s (time x%.1f)", state.on ? "on" : "off",
		reduce ? " (reduce motion)" : "", state.speed);
}

/* ---------------------------------------------------------------- the ghost */

static bool
accepts_no_input(struct wlr_scene_buffer *buffer, double *sx, double *sy)
{
	return false;
}

static void
handle_ghost_destroy(struct wl_listener *listener, void *data)
{
	/* Its tree went away with the desktop it was on; its nodes are about to */
	struct ghost *ghost = wl_container_of(listener, ghost, destroy);
	wl_list_remove(&ghost->destroy.link);
	ghost->tree = NULL;
	ghost->nr_items = 0;
}

static void
ghost_finish(struct ghost *ghost)
{
	if (ghost->tree) {
		wlr_scene_node_destroy(&ghost->tree->node);
	}
	free(ghost->items);
	*ghost = (struct ghost){0};
}

static bool
ghost_start(struct ghost *ghost, struct wlr_scene_tree *parent)
{
	ghost->tree = wlr_scene_tree_create(parent);
	if (!ghost->tree) {
		return false;
	}
	ghost->destroy.notify = handle_ghost_destroy;
	wl_signal_add(&ghost->tree->node.events.destroy, &ghost->destroy);
	return true;
}

/* The ghost's node number `index`, of this type: the one it had, or a new one */
static struct item *
ghost_item(struct ghost *ghost, int index, enum wlr_scene_node_type type)
{
	if (index < ghost->nr_items && ghost->items[index].type == type) {
		return &ghost->items[index];
	}
	/* The window's nodes changed from here on: these are made again */
	while (ghost->nr_items > index) {
		wlr_scene_node_destroy(ghost->items[--ghost->nr_items].node);
	}
	if (ghost->nr_items == ghost->alloc) {
		ghost->alloc = ghost->alloc ? ghost->alloc * 2 : 32;
		ghost->items = xrealloc(ghost->items, ghost->alloc * sizeof(*ghost->items));
	}
	struct wlr_scene_node *node = NULL;
	switch (type) {
	case WLR_SCENE_NODE_BUFFER: {
		struct wlr_scene_buffer *buffer = wlr_scene_buffer_create(ghost->tree, NULL);
		if (buffer) {
			buffer->point_accepts_input = accepts_no_input;
			node = &buffer->node;
		}
		break;
	}
	case WLR_SCENE_NODE_RECT: {
		struct wlr_scene_rect *rect =
			wlr_scene_rect_create(ghost->tree, 0, 0, (float[4]) {0});
		if (rect) {
			rect->accepts_input = false;
			node = &rect->node;
		}
		break;
	}
	case WLR_SCENE_NODE_BLUR: {
		struct wlr_scene_blur *blur = wlr_scene_blur_create(ghost->tree, 0, 0);
		if (blur) {
			node = &blur->node;
		}
		break;
	}
	default:
		break;
	}
	if (!node) {
		return NULL;
	}
	/* Shown once it's placed (item_apply) */
	wlr_scene_node_set_enabled(node, false);
	struct item *item = &ghost->items[ghost->nr_items++];
	*item = (struct item){ .type = type, .node = node };
	return item;
}

/* What the surface itself asked for (wp_alpha_modifier): the scene resets it to this on every commit */
static float
surface_alpha(struct wlr_scene_buffer *buffer)
{
	struct wlr_scene_surface *ss = wlr_scene_surface_try_from_buffer(buffer);
	if (!ss) {
		return buffer->opacity;
	}
	const struct wlr_alpha_modifier_surface_v1_state *alpha =
		wlr_alpha_modifier_v1_get_surface_state(ss->surface);
	return alpha ? CLAMP((float)alpha->multiplier, 0.0f, 1.0f) : 1.0f;
}

static void
sync_buffer(struct ghost *ghost, int *count, struct wlr_scene_buffer *from, int x, int y)
{
	if (!from->buffer) {
		return;
	}
	struct item *item = ghost_item(ghost, *count, WLR_SCENE_NODE_BUFFER);
	if (!item) {
		return;
	}
	(*count)++;
	struct wlr_scene_buffer *to = wlr_scene_buffer_from_node(item->node);
	if (to->buffer != from->buffer) {
		const struct wlr_scene_buffer_set_buffer_options options = {
			.wait_timeline = from->WLR_PRIVATE.wait_timeline,
			.wait_point = from->WLR_PRIVATE.wait_point,
		};
		wlr_scene_buffer_set_buffer_with_options(to, from->buffer, &options);
	}
	wlr_scene_buffer_set_filter_mode(to, from->filter_mode);
	wlr_scene_buffer_set_transform(to, from->transform);
	wlr_scene_buffer_set_transfer_function(to, from->transfer_function);
	wlr_scene_buffer_set_primaries(to, from->primaries);
	wlr_scene_buffer_set_color_encoding(to, from->color_encoding);
	wlr_scene_buffer_set_color_range(to, from->color_range);

	int width = from->dst_width, height = from->dst_height;
	if (width <= 0 || height <= 0) {
		width = from->buffer->width;
		height = from->buffer->height;
		wlr_output_transform_coords(from->transform, &width, &height);
	}
	item->x = x;
	item->y = y;
	item->width = width;
	item->height = height;
	item->alpha = surface_alpha(from);
	item->corners = from->corners;
	item->src = from->src_box;
	item->buffer_width = from->buffer->width;
	item->buffer_height = from->buffer->height;
	item->transform = from->transform;
}

static void
sync_node(struct ghost *ghost, int *count, struct wlr_scene_node *node, int x, int y, bool closing)
{
	switch (node->type) {
	case WLR_SCENE_NODE_TREE: {
		struct wlr_scene_tree *tree = wlr_scene_tree_from_node(node);
		struct wlr_scene_node *child;
		wl_list_for_each(child, &tree->children, link) {
			/* A window's blurs are off because this module turned them off (view_hide) */
			/* A closing window's surfaces were switched off by its unmap, moments ago; their pictures are still there */
			if (child->enabled || child->type == WLR_SCENE_NODE_BLUR
					|| (closing && child->type == WLR_SCENE_NODE_TREE)) {
				sync_node(ghost, count, child, x + child->x, y + child->y, closing);
			}
		}
		break;
	}
	case WLR_SCENE_NODE_BUFFER:
		sync_buffer(ghost, count, wlr_scene_buffer_from_node(node), x, y);
		break;
	case WLR_SCENE_NODE_RECT: {
		struct wlr_scene_rect *rect = wlr_scene_rect_from_node(node);
		if (rect->color[3] == 0 || rect->width <= 0 || rect->height <= 0) {
			break;
		}
		struct item *item = ghost_item(ghost, *count, node->type);
		if (item) {
			(*count)++;
			item->x = x;
			item->y = y;
			item->width = rect->width;
			item->height = rect->height;
			memcpy(item->color, rect->color, sizeof(item->color));
			item->corners = rect->corners;
			item->alpha = 1;
		}
		break;
	}
	case WLR_SCENE_NODE_BLUR: {
		struct wlr_scene_blur *blur = wlr_scene_blur_from_node(node);
		if (blur->width <= 0 || blur->height <= 0) {
			break;
		}
		struct item *item = ghost_item(ghost, *count, node->type);
		if (item) {
			(*count)++;
			item->x = x;
			item->y = y;
			item->width = blur->width;
			item->height = blur->height;
			item->corners = blur->corners;
			item->alpha = blur->alpha;
		}
		break;
	}
	default:
		break;
	}
}

/* The ghost shows the window as it is now: its frame, then its content, whether or not they're hidden */
static void
ghost_sync(struct ghost *ghost, struct view *view, bool closing)
{
	if (!ghost->tree) {
		return;
	}
	int count = 0;
	if (view->ssd) {
		struct wlr_scene_node *node = &view->ssd->tree->node;
		sync_node(ghost, &count, node, node->x, node->y, false);
	}
	if (view->content_tree && !view->shaded) {
		struct wlr_scene_node *node = &view->content_tree->node;
		sync_node(ghost, &count, node, node->x, node->y, closing);
	}
	while (ghost->nr_items > count) {
		wlr_scene_node_destroy(ghost->items[--ghost->nr_items].node);
	}
	ghost->ref = view->current;
}

/* Only the part inside [lo, hi) of a side; returns false when none of it is */
static bool
crop(int *pos, int *size, int lo, int hi, double *src_pos, double *src_size)
{
	int start = MAX(*pos, lo), end = MIN(*pos + *size, hi);
	if (start >= end) {
		return false;
	}
	double per = *src_size / *size;
	*src_pos += (start - *pos) * per;
	*src_size = (end - start) * per;
	*pos = start;
	*size = end - start;
	return true;
}

static struct fx_corner_radii
scaled_corners(struct fx_corner_radii c, double k)
{
	return corner_radii_new(lround(c.top_left * k), lround(c.top_right * k),
		lround(c.bottom_right * k), lround(c.bottom_left * k));
}

/*
 * Places a node. Its fields are written directly and one setter is made to see a change, so the scene works out the
 * node's visible part and its damage once instead of once for each of them.
 */
static void
item_apply(struct item *item, struct wlr_box ref, struct wlr_fbox box, double alpha,
		const struct wlr_box *clip)
{
	double kx = box.width / ref.width, ky = box.height / ref.height;
	int x = lround(box.x + item->x * kx);
	int y = lround(box.y + item->y * ky);
	int width = lround(box.x + (item->x + item->width) * kx) - x;
	int height = lround(box.y + (item->y + item->height) * ky) - y;
	struct wlr_fbox src = item->src;
	bool visible = width > 0 && height > 0 && alpha > 0;

	if (visible && clip) {
		if (wlr_fbox_empty(&src)) {
			src = (struct wlr_fbox){ 0, 0, item->buffer_width, item->buffer_height };
		}
		int px = x, py = y, pw = width, ph = height;
		visible = crop(&px, &pw, clip->x, clip->x + clip->width, &src.x, &src.width)
			&& crop(&py, &ph, clip->y, clip->y + clip->height, &src.y, &src.height);
		bool cropped = pw != width || ph != height;
		if (visible && cropped && item->type == WLR_SCENE_NODE_BUFFER
				&& item->transform != WL_OUTPUT_TRANSFORM_NORMAL) {
			/* Rare (a turned buffer, partly off the screen): not worth its own arithmetic */
			visible = false;
		}
		if (!cropped) {
			src = item->src;
		}
		x = px;
		y = py;
		width = pw;
		height = ph;
	}
	if (!visible) {
		wlr_scene_node_set_enabled(item->node, false);
		return;
	}

	struct fx_corner_radii corners = scaled_corners(item->corners, MIN(kx, ky));
	bool moved = item->node->x != x || item->node->y != y;
	item->node->x = x;
	item->node->y = y;

	switch (item->type) {
	case WLR_SCENE_NODE_BUFFER: {
		struct wlr_scene_buffer *buffer = wlr_scene_buffer_from_node(item->node);
		float opacity = CLAMP(item->alpha * (float)alpha, 0.0f, 1.0f);
		if (moved || buffer->dst_width != width || buffer->dst_height != height
				|| !wlr_fbox_equal(&buffer->src_box, &src)
				|| !fx_corner_radii_eq(buffer->corners, corners)
				|| buffer->opacity != opacity) {
			buffer->dst_width = width;
			buffer->dst_height = height;
			buffer->src_box = src;
			buffer->corners = corners;
			buffer->opacity = -1;
			wlr_scene_buffer_set_opacity(buffer, opacity);
		}
		break;
	}
	case WLR_SCENE_NODE_RECT: {
		struct wlr_scene_rect *rect = wlr_scene_rect_from_node(item->node);
		float color[4];
		for (int i = 0; i < 4; i++) {
			color[i] = item->color[i] * (float)alpha;
		}
		if (moved || rect->width != width || rect->height != height
				|| !fx_corner_radii_eq(rect->corners, corners)
				|| memcmp(rect->color, color, sizeof(color))) {
			memcpy(rect->color, color, sizeof(color));
			rect->corners = corners;
			rect->width = -1;
			wlr_scene_rect_set_size(rect, width, height);
		}
		break;
	}
	case WLR_SCENE_NODE_BLUR: {
		struct wlr_scene_blur *blur = wlr_scene_blur_from_node(item->node);
		float a = CLAMP(item->alpha * (float)alpha, 0.0f, 1.0f);
		if (moved || blur->width != width || blur->height != height
				|| !fx_corner_radii_eq(blur->corners, corners) || blur->alpha != a) {
			blur->corners = corners;
			blur->alpha = a;
			blur->width = -1;
			wlr_scene_blur_set_size(blur, width, height);
		}
		break;
	}
	default:
		break;
	}
	wlr_scene_node_set_enabled(item->node, true);
}

static void
ghost_apply(struct ghost *ghost, struct wlr_fbox box, double alpha, const struct wlr_box *clip)
{
	if (!ghost->tree) {
		return;
	}
	bool drawable = ghost->ref.width > 0 && ghost->ref.height > 0
		&& box.width >= 1 && box.height >= 1;
	for (int i = 0; i < ghost->nr_items; i++) {
		if (drawable) {
			item_apply(&ghost->items[i], ghost->ref, box, alpha, clip);
		} else {
			wlr_scene_node_set_enabled(ghost->items[i].node, false);
		}
	}
}

/* ---------------------------------------------------------------- the real window */

static void
content_hide(struct wlr_scene_node *node, bool hide)
{
	switch (node->type) {
	case WLR_SCENE_NODE_TREE: {
		struct wlr_scene_tree *tree = wlr_scene_tree_from_node(node);
		struct wlr_scene_node *child;
		wl_list_for_each(child, &tree->children, link) {
			content_hide(child, hide);
		}
		break;
	}
	case WLR_SCENE_NODE_BUFFER: {
		struct wlr_scene_buffer *buffer = wlr_scene_buffer_from_node(node);
		if (wlr_scene_surface_try_from_buffer(buffer)) {
			wlr_scene_buffer_set_opacity(buffer, hide ? 0 : surface_alpha(buffer));
		}
		break;
	}
	case WLR_SCENE_NODE_BLUR:
		wlr_scene_node_set_enabled(node, !hide);
		break;
	default:
		break;
	}
}

/*
 * The real window isn't seen while its ghost moves. Its surfaces stay in the scene, drawn with nothing, so the app
 * still gets its frames and stays on its screen; called before every frame, since a commit shows them again.
 */
static void
view_hide(struct view *view, bool hide)
{
	if (view->ssd) {
		wlr_scene_node_set_enabled(&view->ssd->tree->node, !hide);
	}
	if (view->content_tree) {
		content_hide(&view->content_tree->node, hide);
	}
}

struct wlr_scene_node *
motion_node_at(double lx, double ly, double *sx, double *sy)
{
	struct motion *m;
	if (state.ready) {
		wl_list_for_each(m, &state.motions, link) {
			m->frame_lent = m->live && m->view && m->view->ssd
				&& !m->view->ssd->tree->node.enabled;
			if (m->frame_lent) {
				/* Not wlr_scene_node_set_enabled(): nothing is to be drawn or damaged by this */
				m->view->ssd->tree->node.enabled = true;
			}
		}
	}
	struct wlr_scene_node *node =
		wlr_scene_node_at(&server.scene->tree.node, lx, ly, sx, sy);
	if (state.ready) {
		wl_list_for_each(m, &state.motions, link) {
			if (m->frame_lent) {
				m->view->ssd->tree->node.enabled = false;
				m->frame_lent = false;
			}
		}
	}
	return node;
}

/* ---------------------------------------------------------------- one animation */

static void
trace(const char *what, struct motion *m)
{
	if (state.trace) {
		fprintf(state.trace, "%s %lld %s %.0f %.0f %.0f %.0f %.2f %s\n", what,
			(long long)now_ms(), kind_names[m->kind], m->shown.x, m->shown.y,
			m->shown.width, m->shown.height, m->shown_alpha,
			m->view ? m->view->app_id : "-");
		fflush(state.trace);
	}
}

static void
motion_free(struct motion *m)
{
	trace("end", m);
	if (m->view) {
		if (m->live) {
			view_hide(m->view, false);
		}
		m->view->motion = NULL;
	}
	ghost_finish(&m->before);
	ghost_finish(&m->now);
	wl_list_remove(&m->link);
	free(m);
}

void
motion_end_all(void)
{
	if (!state.ready) {
		return;
	}
	struct motion *m, *tmp;
	wl_list_for_each_safe(m, tmp, &state.motions, link) {
		motion_free(m);
	}
}

/*
 * Animations are drawn by the outputs' frames. When none comes (the screen went off or was unplugged), this ends what
 * is left; it is set only while something moves.
 */
static int
handle_timer(void *data)
{
	int64_t now = now_ms();
	struct motion *m, *tmp;
	wl_list_for_each_safe(m, tmp, &state.motions, link) {
		int64_t start = m->start ? m->start : m->created + 200;
		if (now > start + m->duration + 100) {
			motion_free(m);
		}
	}
	if (!wl_list_empty(&state.motions)) {
		wl_event_source_timer_update(state.timer, 200);
	}
	return 0;
}

static bool
output_on(struct output *output)
{
	return output_is_usable(output) && output->wlr_output->enabled;
}

static bool
output_has_fullscreen(struct output *output)
{
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (view->fullscreen && view->mapped && !view->minimized && view->output == output
				&& (view->workspace == server.workspaces.current
					|| view->visible_on_all_workspaces)) {
			return true;
		}
	}
	return false;
}

static bool
motion_allowed(void)
{
	if (!state.ready || !state.on || (state.software && !state.force)) {
		return false;
	}
	if (server.session_lock_manager && server.session_lock_manager->locked) {
		return false;
	}
	if (server.input_mode == LAB_INPUT_STATE_CYCLE) {
		return false;
	}
	return state.force || now_ms() >= state.quiet_until;
}

/* Is there anything to see: its desktop is shown, on a screen that's on, with no full-screen game there? */
static bool
view_allowed(struct view *view)
{
	if (!motion_allowed() || !view->scene_tree || !view->content_tree
			|| !output_on(view->output) || output_has_fullscreen(view->output)) {
		return false;
	}
	int lx, ly;
	return wlr_scene_node_coords(&view->scene_tree->node.parent->node, &lx, &ly);
}

static struct motion *
motion_new(enum motion_kind kind, struct view *view, struct wlr_scene_tree *parent, int duration)
{
	struct motion *m = znew(*m);
	m->kind = kind;
	m->view = view;
	m->output = view->output;
	m->created = now_ms();
	m->duration = MAX(1, lround(duration * state.speed * state.test_factor));
	m->shown = m->from = fbox(view->current);
	m->shown_alpha = m->from_alpha = 1;
	wl_list_insert(state.motions.prev, &m->link);
	if (!ghost_start(&m->now, parent)) {
		m->view = NULL;
		motion_free(m);
		return NULL;
	}
	if (kind != MOTION_SWITCH_OUT) {
		wlr_scene_node_place_below(&m->now.tree->node, &view->scene_tree->node);
	}

	if (!state.timer) {
		state.timer = wl_event_loop_add_timer(server.wl_event_loop, handle_timer, NULL);
	}
	if (state.timer) {
		wl_event_source_timer_update(state.timer, m->duration + 350);
	}
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (output_on(output)) {
			wlr_output_schedule_frame(output->wlr_output);
		}
	}
	return m;
}

/* How the view is shown right now, mid-animation or at rest; its animation, if any, is over after this */
static struct wlr_fbox
view_take_shown(struct view *view, double *alpha)
{
	struct wlr_fbox shown = fbox(view->current);
	*alpha = 1;
	if (view->motion) {
		shown = view->motion->shown;
		*alpha = view->motion->shown_alpha;
		motion_free(view->motion);
	}
	return shown;
}

/* Where a minimized window goes: its button on the bar, else the bar's side of the screen */
static struct wlr_fbox
minimized_box(struct view *view)
{
	struct wlr_fbox box = fbox(view->current);
	if (box.width < 1 || box.height < 1) {
		return box;
	}
	double cx, cy, size;
	if (!wlr_box_empty(&view->icon_box)) {
		cx = view->icon_box.x + view->icon_box.width / 2.0;
		cy = view->icon_box.y + view->icon_box.height / 2.0;
		size = MAX(view->icon_box.width, view->icon_box.height);
	} else {
		struct wlr_box full;
		wlr_output_layout_get_box(server.output_layout, view->output->wlr_output, &full);
		struct wlr_box area = view->output->usable_area;
		int top = area.y, left = area.x;
		int bottom = full.height - area.y - area.height;
		int right = full.width - area.x - area.width;
		cx = CLAMP(box.x + box.width / 2, full.x, full.x + full.width);
		cy = CLAMP(box.y + box.height / 2, full.y, full.y + full.height);
		if (top > bottom && top >= left && top >= right) {
			cy = full.y + top / 2.0;
		} else if (left > bottom && left >= right) {
			cx = full.x + left / 2.0;
		} else if (right > bottom) {
			cx = full.x + full.width - right / 2.0;
		} else {
			cy = full.y + full.height - bottom / 2.0;
		}
		size = 48;
	}
	double scale = CLAMP(size / MAX(box.width, box.height), 0.02, 0.5);
	return (struct wlr_fbox){
		.x = cx - box.width * scale / 2,
		.y = cy - box.height * scale / 2,
		.width = box.width * scale,
		.height = box.height * scale,
	};
}

/* ---------------------------------------------------------------- what starts them */

void
motion_view_shown(struct view *view)
{
	bool back = view->was_hidden_minimized;
	view->was_hidden_minimized = false;
	if (!view_allowed(view)) {
		motion_view_end(view);
		return;
	}
	if (back) {
		struct wlr_fbox from = minimized_box(view);
		double alpha = 0;
		if (view->motion) {
			from = view_take_shown(view, &alpha);
		}
		struct motion *m = motion_new(MOTION_RESTORE, view, view->scene_tree->node.parent, SLOW);
		if (m) {
			m->live = true;
			m->from = m->shown = from;
			m->from_alpha = m->shown_alpha = alpha;
			view->motion = m;
		}
		return;
	}
	motion_view_end(view);
	struct motion *m = motion_new(MOTION_OPEN, view, view->scene_tree->node.parent, NORMAL);
	if (m) {
		m->live = true;
		m->from_scaled = true;
		m->from_alpha = m->shown_alpha = 0;
		view->motion = m;
	}
}

void
motion_view_hiding(struct view *view)
{
	view->was_hidden_minimized = view->mapped && view->minimized;
	if (!view_allowed(view) || wlr_box_empty(&view->current)) {
		motion_view_end(view);
		return;
	}
	enum motion_kind kind = view->was_hidden_minimized ? MOTION_MINIMIZE : MOTION_CLOSE;
	double alpha;
	struct wlr_fbox from = view_take_shown(view, &alpha);
	struct motion *m = motion_new(kind, view, view->scene_tree->node.parent,
		kind == MOTION_MINIMIZE ? SLOW : QUICK);
	if (!m) {
		return;
	}
	ghost_sync(&m->now, view, kind == MOTION_CLOSE);
	ghost_apply(&m->now, from, alpha, NULL);
	m->from = m->shown = from;
	m->from_alpha = m->shown_alpha = alpha;
	if (kind == MOTION_MINIMIZE) {
		m->to = minimized_box(view);
		view->motion = m;
	} else {
		/* The app is gone: only its picture is left */
		m->to = scaled(from, OPEN_SCALE);
		m->view = NULL;
	}
}

void
motion_view_glide(struct view *view)
{
	if (!view->mapped || view->minimized || view->fullscreen || wlr_box_empty(&view->current)
			|| !view_allowed(view)) {
		motion_view_end(view);
		return;
	}
	/* Its size is on its way already (snap after unmaximize): the same glide, to the new end */
	if (view->motion && view->motion->kind == MOTION_GLIDE && !view->motion->start) {
		return;
	}
	double alpha;
	struct wlr_fbox from = view_take_shown(view, &alpha);
	struct motion *m = motion_new(MOTION_GLIDE, view, view->scene_tree->node.parent, SLOW);
	if (!m) {
		return;
	}
	m->live = true;
	m->from = m->shown = m->end = from;
	m->from_alpha = m->shown_alpha = alpha;
	if (ghost_start(&m->before, view->scene_tree->node.parent)) {
		wlr_scene_node_place_above(&m->before.tree->node, &m->now.tree->node);
		ghost_sync(&m->before, view, false);
	}
	view->motion = m;
}

void
motion_view_end(struct view *view)
{
	if (view->motion) {
		motion_free(view->motion);
	}
}

void
motion_view_destroy(struct view *view)
{
	if (view->motion && view->motion->kind == MOTION_MINIMIZE) {
		view->motion->view = NULL;
		view->motion = NULL;
	}
	motion_view_end(view);
}

void
motion_set_icon_box(struct view *view, struct wlr_surface *bar, struct wlr_box box)
{
	view->icon_box = (struct wlr_box){0};
	/* A layer surface's data is its tree in the scene (layers.c) */
	if (!bar || !wlr_layer_surface_v1_try_from_wlr_surface(bar) || !bar->data
			|| box.width <= 0 || box.height <= 0) {
		return;
	}
	struct wlr_scene_tree *tree = bar->data;
	int lx, ly;
	wlr_scene_node_coords(&tree->node, &lx, &ly);
	box.x += lx;
	box.y += ly;
	view->icon_box = box;
}

/* ---------------------------------------------------------------- the slide between desktops */

static int
workspace_index(struct workspace *workspace)
{
	int i = 0;
	struct workspace *w;
	wl_list_for_each(w, &server.workspaces.all, link) {
		if (w == workspace) {
			break;
		}
		i++;
	}
	return i;
}

static bool
view_slides(struct view *view, struct workspace *workspace)
{
	return view && view->workspace == workspace && !view->visible_on_all_workspaces
		&& view != server.grabbed_view && view->mapped && !view->minimized
		&& !wlr_box_empty(&view->current) && view->content_tree && output_on(view->output);
}

/* 0 to 1: how far the slide that's on is */
static double
slide_progress(struct motion *m, int64_t now)
{
	return m->start ? (double)(now - m->start) / m->duration : 0;
}

void
motion_switch_begin(struct workspace *from, struct workspace *to)
{
	if (!state.ready) {
		return;
	}
	/* Switching again before the last slide is over: on from where it is */
	double at = 0;
	struct motion *m;
	wl_list_for_each(m, &state.motions, link) {
		if (m->kind == MOTION_SWITCH_IN || m->kind == MOTION_SWITCH_OUT) {
			at = mix(state.slide.from, 0, ease(slide_progress(m, now_ms())));
			break;
		}
	}
	motion_end_all();
	state.slide.dir = 0;
	if (!motion_allowed()) {
		return;
	}
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (view->fullscreen && view->mapped && !view->minimized
				&& (view->workspace == from || view->workspace == to
					|| view->visible_on_all_workspaces)) {
			return;
		}
	}
	state.slide.dir = workspace_index(to) > workspace_index(from) ? 1 : -1;
	state.slide.from = at + state.slide.dir;

	if (!state.out_tree) {
		state.out_tree = lab_wlr_scene_tree_create(server.workspace_tree);
	}
	wlr_scene_node_lower_to_bottom(&state.out_tree->node);

	/* Back to front, as they are on the desktop that leaves */
	for (size_t i = 0; i < 3; i++) {
		static const enum view_layer layers[] = {
			VIEW_LAYER_ALWAYS_ON_BOTTOM, VIEW_LAYER_NORMAL, VIEW_LAYER_ALWAYS_ON_TOP,
		};
		struct wlr_scene_node *node;
		wl_list_for_each(node, &from->view_trees[layers[i]]->children, link) {
			struct node_descriptor *desc = node->data;
			view = desc && desc->type == LAB_NODE_VIEW ? desc->view : NULL;
			if (!view_slides(view, from)) {
				continue;
			}
			m = motion_new(MOTION_SWITCH_OUT, view, state.out_tree, SLOW);
			if (m) {
				ghost_sync(&m->now, view, false);
				m->view = NULL;
			}
		}
	}
}

void
motion_switch_end(struct workspace *to)
{
	if (!state.ready || !state.slide.dir) {
		return;
	}
	struct view *view;
	wl_list_for_each(view, &server.views, link) {
		if (!view_slides(view, to)) {
			continue;
		}
		motion_view_end(view);
		struct motion *m = motion_new(MOTION_SWITCH_IN, view, view->scene_tree->node.parent, SLOW);
		if (m) {
			m->live = true;
			view->motion = m;
		}
	}
}

/* ---------------------------------------------------------------- each frame */

/* One end of the window for "pour": the edge nearest the dock runs ahead, the far one follows */
static void
pour_axis(double from, double size, double to, double to_size, double t, double *pos, double *len)
{
	bool down = to + to_size / 2 > from + size / 2;
	double lead = ease(CLAMP(t * 1.7, 0, 1)), late = ease(CLAMP((t - 0.3) / 0.7, 0, 1));
	double a = mix(from, to, down ? late : lead);
	double b = mix(from + size, to + to_size, down ? lead : late);
	*pos = a;
	*len = MAX(b - a, 1);
}

/* The window on its way into the dock (t 0) or in it (t 1): long and thin in between, as it's poured */
static struct wlr_fbox
pour(struct wlr_fbox from, struct wlr_fbox to, double t)
{
	struct wlr_fbox box;
	double dx = fabs(to.x + to.width / 2 - from.x - from.width / 2);
	double dy = fabs(to.y + to.height / 2 - from.y - from.height / 2);
	double k = ease(t);
	if (dy >= dx * 0.6) {
		pour_axis(from.y, from.height, to.y, to.height, t, &box.y, &box.height);
		box.x = mix(from.x, to.x, k);
		box.width = mix(from.width, to.width, k);
	} else {
		pour_axis(from.x, from.width, to.x, to.width, t, &box.x, &box.width);
		box.y = mix(from.y, to.y, k);
		box.height = mix(from.height, to.height, k);
	}
	return box;
}

/* Sets the animation's nodes for this moment; false when it's over */
static bool
motion_step(struct motion *m, int64_t now)
{
	struct view *view = m->view;
	if (m->live) {
		int lx, ly;
		if (!view || !view->content_tree || !wlr_scene_node_coords(&view->scene_tree->node, &lx, &ly)) {
			return false;
		}
	}
	if (!m->now.tree) {
		return false;
	}
	if (!m->start) {
		/* Half a frame in, so that its first frame already moves */
		m->start = now - 8;
	}
	double t = (double)(now - m->start) / m->duration;
	if (t >= 1) {
		return false;
	}
	double k = ease(t);

	if (view && m->kind != MOTION_SWITCH_OUT) {
		/* The window may have been raised or put on another desktop meanwhile */
		wlr_scene_node_reparent(&m->now.tree->node, view->scene_tree->node.parent);
		wlr_scene_node_place_below(&m->now.tree->node, &view->scene_tree->node);
	}
	if (m->live) {
		ghost_sync(&m->now, view, false);
		view_hide(view, true);
	}

	struct wlr_fbox box = m->from;
	struct wlr_box clip, *clipped = NULL;
	double alpha = 1;
	switch (m->kind) {
	case MOTION_OPEN:
	case MOTION_RESTORE: {
		struct wlr_fbox end = fbox(view->current);
		struct wlr_fbox from = m->from_scaled ? scaled(end, OPEN_SCALE) : m->from;
		box = (struct wlr_fbox){
			mix(from.x, end.x, k), mix(from.y, end.y, k),
			mix(from.width, end.width, k), mix(from.height, end.height, k),
		};
		alpha = mix(m->from_alpha, 1, k);
		if (state.pour && m->kind == MOTION_RESTORE) {
			/* the same way back out */
			box = pour(end, from, 1 - t);
			alpha = mix(m->from_alpha, 1, CLAMP(t * 4, 0, 1));
		}
		break;
	}
	case MOTION_CLOSE:
	case MOTION_MINIMIZE:
		box = (struct wlr_fbox){
			mix(m->from.x, m->to.x, k), mix(m->from.y, m->to.y, k),
			mix(m->from.width, m->to.width, k), mix(m->from.height, m->to.height, k),
		};
		alpha = mix(m->from_alpha, 0, k);
		if (state.pour && m->kind == MOTION_MINIMIZE) {
			box = pour(m->from, m->to, t);
			/* seen all the way down, gone as it lands */
			alpha = mix(m->from_alpha, 0, CLAMP((t - 0.8) / 0.2, 0, 1));
		}
		break;
	case MOTION_GLIDE: {
		/* To where it's going, before the app has drawn itself at that size */
		struct wlr_fbox end = fbox(wlr_box_empty(&view->pending) ? view->current : view->pending);
		if (fabs(end.x - m->end.x) > 2 || fabs(end.y - m->end.y) > 2
				|| fabs(end.width - m->end.width) > 2 || fabs(end.height - m->end.height) > 2) {
			/* The end moved (the app chose another size): on from here, not a jump */
			if (t > 0.1 && m->rebases < MAX_REBASES) {
				m->rebases++;
				m->from = m->shown;
				m->from_alpha = m->shown_alpha;
				m->start = now;
				k = 0;
			}
			m->end = end;
		}
		box = (struct wlr_fbox){
			mix(m->from.x, end.x, k), mix(m->from.y, end.y, k),
			mix(m->from.width, end.width, k), mix(m->from.height, end.height, k),
		};
		alpha = mix(m->from_alpha, 1, k);
		break;
	}
	case MOTION_SWITCH_IN:
	case MOTION_SWITCH_OUT: {
		struct wlr_box screen = {0};
		struct output *output;
		wl_list_for_each(output, &server.outputs, link) {
			if (output == m->output) {
				wlr_output_layout_get_box(server.output_layout, output->wlr_output, &screen);
			}
		}
		if (wlr_box_empty(&screen)) {
			return false;
		}
		double at = mix(state.slide.from, 0, k);
		if (m->kind == MOTION_SWITCH_OUT) {
			at -= state.slide.dir;
		}
		box = fbox(m->now.ref);
		box.x += at * screen.width;
		if (wl_list_length(&server.outputs) > 1) {
			/* Not over the screen next to it */
			clip = screen;
			clipped = &clip;
		}
		break;
	}
	}
	m->shown = box;
	m->shown_alpha = alpha;
	ghost_apply(&m->now, box, alpha, clipped);

	if (m->kind == MOTION_GLIDE && m->before.tree) {
		wlr_scene_node_reparent(&m->before.tree->node, view->scene_tree->node.parent);
		wlr_scene_node_place_above(&m->before.tree->node, &m->now.tree->node);
		bool resized = m->before.ref.width != view->current.width
			|| m->before.ref.height != view->current.height;
		if (resized && !m->resized) {
			m->resized = now;
		}
		/* Until then the two are the same picture: one is enough */
		double left = m->start + m->duration - m->resized;
		double fade = m->resized && left > 0 ? 1 - (now - m->resized) / left : 0;
		ghost_apply(&m->before, box, alpha * fade, NULL);
	}
	trace("step", m);
	return true;
}

/*
 * Two frames in a row that took over twice their time: this PC can't keep up right now, so what moves goes to its end
 * at once (never lag). When it keeps happening, no animations for a minute.
 */
static bool
too_slow(struct output *output, int64_t now)
{
	int64_t last = output->motion_last;
	output->motion_last = now;
	if (state.force || !last) {
		output->motion_late = 0;
		return false;
	}
	int refresh = output->wlr_output->refresh;   /* mHz */
	double frame = refresh > 0 ? 1000000.0 / refresh : 16.7;
	if (now - last <= MAX(2.5 * frame, 34)) {
		output->motion_late = 0;
		return false;
	}
	if (++output->motion_late < 2) {
		return false;
	}
	output->motion_late = 0;
	return true;
}

static bool
touches(struct motion *m, struct output *output)
{
	if (m->output == output) {
		return true;
	}
	struct wlr_box box = {
		.x = floor(m->shown.x), .y = floor(m->shown.y),
		.width = ceil(m->shown.width) + 1, .height = ceil(m->shown.height) + 1,
	};
	return wlr_output_layout_intersects(server.output_layout, output->wlr_output, &box);
}

void
motion_frame(struct output *output)
{
	if (state.trace) {
		fprintf(state.trace, "frame %lld %s %d\n", (long long)now_ms(), output->wlr_output->name,
			state.ready ? wl_list_length(&state.motions) : 0);
		fflush(state.trace);
	}
	if (!state.ready || wl_list_empty(&state.motions)) {
		output->motion_last = 0;
		return;
	}
	if (!motion_allowed()) {
		motion_end_all();
		return;
	}
	int64_t now = now_ms();
	if (too_slow(output, now)) {
		motion_end_all();
		if (++state.drops >= MAX_DROPS) {
			state.drops = 0;
			state.quiet_until = now + QUIET_MS;
			wlr_log(WLR_INFO, "firebox: too slow for animations right now, none for a minute");
		}
		return;
	}
	bool more = false;
	struct motion *m, *tmp;
	wl_list_for_each_safe(m, tmp, &state.motions, link) {
		if (!motion_step(m, now)) {
			state.drops = 0;
			motion_free(m);
		} else if (touches(m, output)) {
			more = true;
		}
	}
	if (more) {
		wlr_output_schedule_frame(output->wlr_output);
	} else {
		output->motion_last = 0;
	}
}

/* ---------------------------------------------------------------- start and end */

void
motion_init(void)
{
	wl_list_init(&state.motions);
	state.test_factor = 1;
	/* wlroots draws without a graphics card only when it's told it may */
	const char *software = getenv("WLR_RENDERER_ALLOW_SOFTWARE");
	state.software = (software && !strcmp(software, "1")) || wlr_renderer_is_pixman(server.renderer);
	/* CI (firebox-motion-test.sh): "force" and how many times longer they take ("force:10") */
	const char *test = getenv("FIREBOX_MOTION_TEST");
	if (test && !strncmp(test, "force", 5)) {
		state.force = true;
		if (test[5] == ':') {
			state.test_factor = CLAMP(atof(test + 6), 0.1, 100.0);
		}
	}
	const char *path = getenv("FIREBOX_MOTION_TRACE");
	if (path && *path) {
		state.trace = fopen(path, "a");
	}
	read_settings();
	state.ready = true;
}

void
motion_reconfigure(void)
{
	motion_end_all();
	state.drops = 0;
	state.quiet_until = 0;
	read_settings();
}

void
motion_finish(void)
{
	if (!state.ready) {
		return;
	}
	motion_end_all();
	state.ready = false;
	if (state.timer) {
		wl_event_source_remove(state.timer);
		state.timer = NULL;
	}
	if (state.trace) {
		fclose(state.trace);
		state.trace = NULL;
	}
}
