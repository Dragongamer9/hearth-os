// SPDX-License-Identifier: GPL-2.0-only
/*
 * Firebox: windows come back where they were (Hearth's Settings > Windows &
 * desktops > Remember where windows were; on unless it's turned off).
 *
 * Each app's last window is remembered: its size, its place on its screen,
 * which screen and desktop, and whether it was maximized or snapped. Its next
 * window opens there, made to fit when the screen is another one now. A second
 * window opens beside the first. Dialogs, fixed-size windows, games and
 * windows that place themselves (many X11 apps) are left alone.
 *
 * While Mantel reopens the apps from last time (SessionRestore.qml says so with
 * a file in the runtime folder), windows go back to the very place they had,
 * one by one, on their desktops, without switching to those desktops.
 *
 * Saved in ~/.local/state/hearth/window-places a few seconds after something
 * changed (never while a window is being dragged), and once as Firebox ends:
 * no timer runs otherwise. Written by a thread of its own and swapped in whole,
 * so a slow drive never holds up the desktop. A broken file is set aside as
 * window-places.bak. No titles are saved, except for Mantel's own windows,
 * which all have one app id: the last part of theirs ("Files").
 */
#define _POSIX_C_SOURCE 200809L
#include "window-memory.h"
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_output.h>
#include <wlr/types/wlr_xdg_shell.h>
#include <wlr/util/log.h>
#include <scenefx/types/wlr_scene.h>
#include "background-effect.h"
#include "common/mem.h"
#include "config/rcxml.h"
#include "labwc.h"
#include "output.h"
#include "regions.h"
#include "session-management.h"
#include "ssd.h"
#include "theme.h"
#include "view.h"
#include "window-rules.h"
#include "workspaces.h"

#if HAVE_XWAYLAND
#include <wlr/xwayland.h>
#include "xwayland.h"
#endif

/* An app's own name for a window, when it says one (wlroots 0.20) */
#if __has_include(<wlr/types/wlr_xdg_toplevel_tag_v1.h>)
#define HAVE_TAG 1
#include <wlr/types/wlr_xdg_toplevel_tag_v1.h>
#else
#define HAVE_TAG 0
#endif

#define SAVE_MS 5000          /* after a change */
#define SETTLED_S 20          /* no window closed for this long: what's open now is what was open */
#define STARTING_S 30         /* apps that start by themselves don't take you to their desktops */
#define SIGNED_IN_S 60        /* until then the list of what was open last time is still being used */
#define REOPENING_S 90        /* how old Mantel's "reopening" note may be */

struct screen {
	char *connector, *id;
	struct wl_list link;
};

static struct {
	struct window_settings settings;
	bool ready;                 /* the file was read (or there was none) */
	struct places places;
	struct wl_event_source *timer;
	bool waiting;               /* the timer is set */
	bool finishing;
	time_t started, last_closed;
	char *written;              /* what's in the file */
	struct wl_list screens;     /* struct screen.link: every one seen */
} mem = { .settings = { .remember = true, .desktop = true, .tabs = true } };

/* ---------------------------------------------------------------- files */

static bool
state_path(char *path, size_t size, const char *more)
{
	const char *xdg = getenv("XDG_STATE_HOME"), *home = getenv("HOME");
	int len;
	if (xdg && *xdg == '/') {
		len = snprintf(path, size, "%s/hearth/window-places%s", xdg, more);
	} else if (home && *home) {
		len = snprintf(path, size, "%s/.local/state/hearth/window-places%s", home, more);
	} else {
		return false;
	}
	return len > 0 && (size_t)len < size;
}

/* The file's text, or NULL with errno (EFBIG: bigger than max) */
static char *
read_file(const char *path, size_t max, size_t *len)
{
	int fd = open(path, O_RDONLY | O_CLOEXEC | O_NONBLOCK);
	if (fd < 0) {
		return NULL;
	}
	struct stat st;
	if (fstat(fd, &st) < 0 || !S_ISREG(st.st_mode)) {
		close(fd);
		errno = EINVAL;
		return NULL;
	}
	if ((uintmax_t)st.st_size > max) {
		close(fd);
		errno = EFBIG;
		return NULL;
	}
	char *text = xzalloc(max + 1);
	size_t got = 0;
	ssize_t n;
	while (got < max && (n = read(fd, text + got, max - got)) != 0) {
		if (n < 0) {
			if (errno == EINTR) {
				continue;
			}
			int error = errno;
			free(text);
			close(fd);
			errno = error;
			return NULL;
		}
		got += n;
	}
	close(fd);
	*len = got;
	return text;
}

struct job {
	char *text;
	bool flush;
	char path[4096], tmp[4112], dir[4096];
};

static pthread_t writer;
static bool writer_there;
static atomic_bool writer_busy;

static void *
write_job(void *data)
{
	struct job *job = data;
	/* the folder, and the one it's in */
	for (char *p = job->dir + 1; *p; p++) {
		if (*p == '/') {
			*p = '\0';
			mkdir(job->dir, 0700);
			*p = '/';
		}
	}
	mkdir(job->dir, 0700);
	int fd = open(job->tmp, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC | O_NOFOLLOW, 0600);
	if (fd >= 0) {
		size_t len = strlen(job->text), done = 0;
		while (done < len) {
			ssize_t n = write(fd, job->text + done, len - done);
			if (n < 0 && errno == EINTR) {
				continue;
			}
			if (n <= 0) {
				break;
			}
			done += n;
		}
		bool ok = done == len && (!job->flush || fsync(fd) == 0);
		ok = close(fd) == 0 && ok;
		if (!ok || rename(job->tmp, job->path) < 0) {
			unlink(job->tmp);
		}
	}
	free(job->text);
	free(job);
	atomic_store(&writer_busy, false);
	return NULL;
}

static void
wait_for_writer(void)
{
	if (writer_there) {
		pthread_join(writer, NULL);
		writer_there = false;
	}
}

/* Takes the text. In a thread, or right here as Firebox ends (no fsync then: it never holds up signing out). */
static void
write_file(char *text)
{
	struct job *job = znew(*job);
	job->text = text;
	job->flush = !mem.finishing;
	if (!state_path(job->path, sizeof(job->path), "")) {
		free(job->text);
		free(job);
		return;
	}
	snprintf(job->tmp, sizeof(job->tmp), "%s.tmp", job->path);
	snprintf(job->dir, sizeof(job->dir), "%s", job->path);
	*strrchr(job->dir, '/') = '\0';

	wait_for_writer();
	atomic_store(&writer_busy, true);
	if (mem.finishing) {
		write_job(job);
	} else if (pthread_create(&writer, NULL, write_job, job) == 0) {
		writer_there = true;
	} else {
		free(job->text);
		free(job);
		atomic_store(&writer_busy, false);
	}
}

static void
read_places(void)
{
	char path[4096], bak[4096];
	places_clear(&mem.places);
	mem.ready = false;
	if (!state_path(path, sizeof(path), "") || !state_path(bak, sizeof(bak), ".bak")) {
		return;
	}
	size_t len = 0;
	char *text = read_file(path, PLACES_FILE_MAX, &len);
	if (!text && errno == ENOENT) {
		mem.ready = true;
		return;
	}
	if (!text && errno != EFBIG) {
		/* it's there but can't be read now: never save over it */
		wlr_log(WLR_ERROR, "firebox: %s couldn't be read; windows' places aren't saved", path);
		return;
	}
	if (!text || !places_read(&mem.places, text, len)) {
		wlr_log(WLR_ERROR, "firebox: %s is broken; it's kept as window-places.bak", path);
		if (rename(path, bak) < 0) {
			free(text);
			return;
		}
	} else {
		mem.written = xstrdup(text);
	}
	free(text);
	mem.ready = true;
}

/* ---------------------------------------------------------------- settings */

/* A true or false in Hearth's flat settings file; the default when it isn't there */
static bool
flag(const char *text, const char *key, bool fallback)
{
	char quoted[64];
	int len = snprintf(quoted, sizeof(quoted), "\"%s\"", key);
	for (const char *p = text; (p = strstr(p, quoted)); p += len) {
		const char *v = p + len;
		v += strspn(v, " \t\r\n");
		if (*v != ':') {
			continue;
		}
		v++;
		v += strspn(v, " \t\r\n");
		return !strncmp(v, "true", 4) ? true : !strncmp(v, "false", 5) ? false : fallback;
	}
	return fallback;
}

static void
read_settings(void)
{
	char path[4096];
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(path, sizeof(path), "%s/nimbus/windows.json", xdg);
	} else {
		snprintf(path, sizeof(path), "%s/.config/nimbus/windows.json", home ? home : "");
	}
	size_t len = 0;
	char *text = read_file(path, 64 * 1024, &len);
	if (!text && errno != ENOENT) {
		return;   /* unreadable just now: as it was */
	}
	const char *t = text ? text : "{}";
	size_t start = strspn(t, " \t\r\n"), end = strlen(t);
	while (end > start && strchr(" \t\r\n", t[end - 1])) {
		end--;
	}
	if (end - start < 2 || t[start] != '{' || t[end - 1] != '}') {
		wlr_log(WLR_ERROR, "firebox: windows.json couldn't be read; its settings stay as they were");
		free(text);
		return;
	}
	mem.settings = (struct window_settings){
		.remember = flag(t, "rememberPlaces", true),
		.desktop = flag(t, "placesDesktop", true),
		.tabs = flag(t, "groupTabs", true),
	};
	free(text);
}

const struct window_settings *
window_settings(void)
{
	return &mem.settings;
}

/* Settings' "Forget saved places": it leaves a note, so a save of ours can't bring them back */
static void
forget_if_asked(void)
{
	char note[4096], path[4096];
	if (!state_path(note, sizeof(note), ".forget") || access(note, F_OK) < 0) {
		return;
	}
	wait_for_writer();
	places_clear(&mem.places);
	zfree(mem.written);
	if (state_path(path, sizeof(path), "")) {
		unlink(path);
	}
	if (state_path(path, sizeof(path), ".bak")) {
		unlink(path);
	}
	unlink(note);
	mem.ready = true;
	wlr_log(WLR_INFO, "firebox: saved window places forgotten");
}

/* ---------------------------------------------------------------- screens */

static void
screen_id(struct wlr_output *output, char *id, size_t size)
{
	id[0] = '\0';
	if (output->make && *output->make && output->model && *output->model) {
		snprintf(id, size, "%s %s %s", output->make, output->model,
			output->serial ? output->serial : "");
	}
}

static struct screen *
screen_seen(const char *connector)
{
	struct screen *screen;
	wl_list_for_each(screen, &mem.screens, link) {
		if (!strcmp(screen->connector, connector)) {
			return screen;
		}
	}
	return NULL;
}

void
window_memory_screens_changed(void)
{
	if (!mem.screens.next) {
		return;
	}
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (!output_is_usable(output) || !output->wlr_output->name) {
			continue;
		}
		char id[512];
		screen_id(output->wlr_output, id, sizeof(id));
		struct screen *screen = screen_seen(output->wlr_output->name);
		if (!screen) {
			screen = znew(*screen);
			screen->connector = xstrdup(output->wlr_output->name);
			wl_list_insert(&mem.screens, &screen->link);
		} else if (!strcmp(screen->id, id)) {
			continue;
		}
		xstrdup_replace(screen->id, id);
	}
}

/* The one usable screen with this make, model and serial number; NULL when none or two have it */
static struct output *
output_from_id(const char *id)
{
	struct output *output, *found = NULL;
	if (!id || !*id) {
		return NULL;
	}
	wl_list_for_each(output, &server.outputs, link) {
		char other[512];
		if (!output_is_usable(output)) {
			continue;
		}
		screen_id(output->wlr_output, other, sizeof(other));
		/* saved ones are cut to PLACES_TEXT_MAX */
		if (!strncmp(other, id, PLACES_TEXT_MAX - 4)) {
			if (found) {
				return NULL;
			}
			found = output;
		}
	}
	return found;
}

struct output *
window_memory_same_screen(const char *connector)
{
	struct screen *screen = connector && mem.screens.next ? screen_seen(connector) : NULL;
	return screen ? output_from_id(screen->id) : NULL;
}

/* ---------------------------------------------------------------- windows */

/* The name an app gives a window: X11's role, or its tag */
static const char *
role_of(struct view *view)
{
#if HAVE_XWAYLAND
	if (view->type == LAB_XWAYLAND_VIEW) {
		struct wlr_xwayland_surface *surface = xwayland_surface_from_view(view);
		return surface ? surface->role : NULL;
	}
#endif
	return view->place_tag;
}

static char *
key_of(struct view *view)
{
	return places_key(view->app_id, role_of(view), view->title,
		background_effect_own_frame(view->app_id));
}

/* A normal window of an app, that may be moved */
static bool
wanted(struct view *view)
{
	return !places_left_alone(view->app_id)
		&& view->impl->contains_window_type
		&& view->impl->contains_window_type(view, LAB_WINDOW_TYPE_NORMAL)
		&& !view->impl->get_parent(view)
		&& !view_has_strut_partial(view)
		&& window_rules_get_property(view, "fixedPosition") != LAB_PROP_TRUE;
}

bool
window_memory_place_of(struct view *view, struct place *place)
{
	const char *connector = view->last_placement.output_name;
	if (!connector || !view->workspace) {
		return false;
	}
	/*
	 * Where the person put it: when its screen is gone for now, that's
	 * still the place on that screen. The corner of the screen is the
	 * difference between the two boxes.
	 */
	struct wlr_box box = view->last_placement.relative_geo;
	if (!view_is_floating(view)) {
		int left = view->last_placement.layout_geo.x - box.x;
		int top = view->last_placement.layout_geo.y - box.y;
		box = view->natural_geometry;
		box.x -= left;
		box.y -= top;
	} else if (wlr_box_empty(&box)) {
		return false;
	}
	if (wlr_box_empty(&box)) {
		box = (struct wlr_box){0};
	}
	struct screen *screen = screen_seen(connector);
	*place = (struct place){
		.screen = view->last_placement.output_name,
		.screen_id = screen ? screen->id : NULL,
		.desktop = view->workspace->name,
		.region = view->tiled_region ? view->tiled_region->name
			: view->tiled_region_evacuate,
		.box = { box.x, box.y, box.width, box.height },
		.maximized = view->maximized,
		.tiled = view->tiled,
		.all_desktops = view->visible_on_all_workspaces,
	};
	return true;
}

/* A day is enough to know which places are used, and saves nothing new when nothing changed */
static int64_t
today(void)
{
	time_t now = time(NULL);
	return now - now % 86400;
}

static void
remember(struct view *view, enum place_kind kind)
{
	struct place place;
	if (!view->place_known || !window_memory_place_of(view, &place)) {
		return;
	}
	place.kind = kind;
	place.key = key_of(view);
	place.when = today();
	if (place.key) {
		places_put(&mem.places, &place);
	}
	free(place.key);
}

/* A window of a program run as somebody else (as admin) is never on the list of what to put back */
static bool
is_mine(struct view *view)
{
	if (view->type == LAB_XDG_SHELL_VIEW) {
		uid_t uid = (uid_t)-1;
		if (!view->surface || !view->surface->resource) {
			return false;
		}
		wl_client_get_credentials(wl_resource_get_client(view->surface->resource),
			NULL, &uid, NULL);
		return uid == getuid();
	}
	pid_t pid = view->impl->get_pid ? view->impl->get_pid(view) : -1;
	if (pid <= 0) {
		return true;   /* X11 apps may not say; it's only a place */
	}
	char path[64];
	struct stat st;
	snprintf(path, sizeof(path), "/proc/%d", (int)pid);
	return stat(path, &st) == 0 && st.st_uid == getuid();
}

/* Mantel is opening the apps from last time (SessionRestore.qml writes this file, and removes it after) */
static bool
reopening(void)
{
	const char *run = getenv("XDG_RUNTIME_DIR");
	char path[4096];
	struct stat st;
	if (!run || (size_t)snprintf(path, sizeof(path), "%s/hearth-reopening-apps", run)
			>= sizeof(path) || stat(path, &st) < 0) {
		return false;
	}
	time_t age = time(NULL) - st.st_mtime;
	return age >= 0 && age < REOPENING_S;
}

static void
save_now(void)
{
	if (!mem.settings.remember || !mem.ready) {
		return;
	}
	/* the front window of each app last, so that it's the one that's kept */
	struct view *view;
	wl_list_for_each_reverse(view, &server.views, link) {
		if (view->mapped) {
			remember(view, PLACE_APP);
		}
	}
	/*
	 * What's open is only noted once no window closed for a while (as you
	 * sign out, apps close one after the other), and not while last time's
	 * windows are still coming back.
	 */
	time_t now = time(NULL);
	if (now - mem.last_closed >= SETTLED_S && now - mem.started >= SIGNED_IN_S
			&& !reopening()) {
		places_remove(&mem.places, PLACE_OPEN, NULL, NULL);
		wl_list_for_each(view, &server.views, link) {
			if (view->mapped && is_mine(view)) {
				remember(view, PLACE_OPEN);
			}
		}
	}
	xdg_sessions_save(&mem.places, today());

	char *text = places_write(&mem.places);
	if (mem.written && !strcmp(text, mem.written)) {
		free(text);
		return;
	}
	free(mem.written);
	mem.written = xstrdup(text);
	write_file(text);
}

static int
handle_timer(void *data)
{
	(void)data;
	mem.waiting = false;
	if (server.input_mode == LAB_INPUT_STATE_MOVE
			|| server.input_mode == LAB_INPUT_STATE_RESIZE
			|| atomic_load(&writer_busy)) {
		window_memory_save_soon();
		return 0;
	}
	save_now();
	return 0;
}

void
window_memory_save_soon(void)
{
	if (mem.waiting || mem.finishing || !mem.settings.remember || !mem.ready) {
		return;
	}
	if (!mem.timer) {
		mem.timer = wl_event_loop_add_timer(server.wl_event_loop, handle_timer, NULL);
		if (!mem.timer) {
			return;
		}
	}
	wl_event_source_timer_update(mem.timer, SAVE_MS);
	mem.waiting = true;
}

void
window_memory_changed(struct view *view)
{
	if (view->mapped && view->place_known) {
		window_memory_save_soon();
	}
}

void
window_memory_closed(struct view *view)
{
	if (mem.finishing || !mem.settings.remember || !mem.ready || !view->place_known) {
		return;
	}
	remember(view, PLACE_APP);
	xdg_session_closed(view, &mem.places, today());
	mem.last_closed = time(NULL);
	window_memory_save_soon();
}

void
window_memory_view_destroy(struct view *view)
{
	zfree(view->place_tag);
}

/* ---------------------------------------------------------------- putting one back */

static struct workspace *
desktop_named(const char *name)
{
	struct workspace *workspace;
	wl_list_for_each(workspace, &server.workspaces.all, link) {
		if (!strcmp(workspace->name, name)) {
			return workspace;
		}
	}
	return NULL;
}

static struct output *
output_for(const struct place *place)
{
	struct output *output = output_from_name(place->screen);
	if (output && *place->screen_id) {
		char id[512];
		screen_id(output->wlr_output, id, sizeof(id));
		if (strncmp(id, place->screen_id, PLACES_TEXT_MAX - 4)) {
			/* another screen is on that connector now */
			struct output *same = output_from_id(place->screen_id);
			return same ? same : output;
		}
	}
	return output ? output : output_from_id(place->screen_id);
}

static struct place_box
to_place_box(struct wlr_box box)
{
	return (struct place_box){ box.x, box.y, box.width, box.height };
}

/* Applies a place to a window that isn't on screen yet. beside: other windows of the same app are open. */
static bool
put(struct view *view, const struct place *place, const struct wl_array *others)
{
	struct output *output = output_for(place);
	if (!output) {
		output = view->output;
	}
	if (!output_is_usable(output)) {
		return false;
	}
	struct wlr_box usable = output_usable_area_in_layout_coords(output);
	struct place_box area = to_place_box(usable);
	struct place_box box = place->box;
	box.x += output->scene_output->x;
	box.y += output->scene_output->y;
	bool sized = box.width > 0 && box.height > 0;
	enum view_axis maximized = place->maximized;
	struct region *region = *place->region ? regions_from_name(place->region, output) : NULL;
	bool snapped = region || place->tiled;

	int nr_others = others->size / sizeof(struct place_box);
	if (nr_others > 0 && maximized != VIEW_AXIS_BOTH) {
		/* not in the first one's half of the screen on top of it */
		snapped = false;
		maximized = VIEW_AXIS_NONE;
	}
	if (!sized && maximized == VIEW_AXIS_NONE && !snapped) {
		return false;
	}
	if (sized) {
		static const int no_frame[4] = {0};   /* window_memory_mapped() leaves room for it */
		if (nr_others > 0) {
			int step = rc.theme->titlebar_height + rc.theme->border_width + 5;
			box = places_beside(box, others->data, nr_others, step, area);
		}
		box = places_fit(box, area, no_frame);
	}

	view_set_output(view, output);
	struct wlr_box geo = { box.x, box.y, box.width, box.height };
	if (maximized == VIEW_AXIS_NONE && !snapped) {
		view_move_resize(view, geo);
	} else {
		/* the place it goes back to when it's restored */
		view->pending = sized ? geo : (struct wlr_box){0};
		if (maximized != VIEW_AXIS_NONE) {
			view_maximize(view, maximized);
		} else if (region) {
			view_snap_to_region(view, region);
		} else {
			view_snap_to_edge(view, place->tiled, /*across_outputs*/ false,
				/*combine*/ false);
		}
	}
	view->place_restored = true;
	return true;
}

static void
go_to_desktop(struct view *view, const struct place *place, bool reopened, bool first)
{
	if (reopened && place->all_desktops) {
		view->visible_on_all_workspaces = true;
	}
	struct workspace *workspace = desktop_named(place->desktop);
	if (!workspace || workspace == server.workspaces.current
			|| view->visible_on_all_workspaces) {
		return;
	}
	if (reopened) {
		view->place_quiet = true;
	} else if (!first || !mem.settings.desktop
			|| time(NULL) - mem.started < STARTING_S) {
		return;
	}
	view_move_to_workspace(view, workspace);
}

static struct place *
open_last_time(const char *key)
{
	for (int i = 0; i < mem.places.count; i++) {
		struct place *place = &mem.places.items[i];
		if (place->kind == PLACE_OPEN && !place->used && !strcmp(place->key, key)) {
			return place;
		}
	}
	return NULL;
}

bool
window_memory_restore(struct view *view)
{
	if (view->been_mapped || view->mapped || view->fullscreen || !wanted(view)
			|| (server.grabbed_view == view)) {
		return false;
	}
	view->place_known = true;
	if (!mem.settings.remember || !mem.ready) {
		return false;
	}

	struct wl_array others;
	wl_array_init(&others);

	/* the app asked for one of its own saved windows */
	bool recover = false;
	struct place *place = xdg_session_restore(view, &mem.places, &recover);
	if (place) {
		go_to_desktop(view, place, recover, /*first*/ false);
		bool done = put(view, place, &others);
		wl_array_release(&others);
		return done;
	}

	char *key = key_of(view);
	if (!key) {
		return false;
	}
	bool done = false;
	place = reopening() ? open_last_time(key) : NULL;
	if (place) {
		place->used = true;   /* the app's next window takes the next one's place */
		go_to_desktop(view, place, /*reopened*/ true, /*first*/ true);
		done = put(view, place, &others);
		goto out;
	}

	/* other windows of this app: beside the front one */
	struct view *other, *front = NULL;
	wl_list_for_each(other, &server.views, link) {
		if (other == view || !other->mapped || !other->place_known) {
			continue;
		}
		char *other_key = key_of(other);
		if (other_key && !strcmp(other_key, key)) {
			if (!front) {
				front = other;
			}
			struct place_box *box = wl_array_add(&others, sizeof(*box));
			if (box) {
				*box = to_place_box(other->pending);
			}
		}
		free(other_key);
	}
	if (front) {
		struct place beside;
		if (window_memory_place_of(front, &beside)) {
			struct place copy = beside;
			copy.region = beside.region ? beside.region : (char *)"";
			copy.screen_id = beside.screen_id ? beside.screen_id : (char *)"";
			done = put(view, &copy, &others);
		}
		goto out;
	}

	place = places_get(&mem.places, PLACE_APP, NULL, key);
	if (place) {
		go_to_desktop(view, place, /*reopened*/ false, /*first*/ true);
		done = put(view, place, &others);
	}
out:
	free(key);
	wl_array_release(&others);
	return done;
}

void
window_memory_mapped(struct view *view)
{
	if (!view->place_restored) {
		return;
	}
	view->place_restored = false;
	if (!view_is_floating(view) || !output_is_usable(view->output)
			|| wlr_box_empty(&view->pending)) {
		return;
	}
	struct border thick = ssd_thickness(view);
	const int frame[4] = { thick.top, thick.right, thick.bottom, thick.left };
	struct place_box was = to_place_box(view->pending);
	struct place_box box = places_fit(was,
		to_place_box(output_usable_area_in_layout_coords(view->output)), frame);
	if (box.x != was.x || box.y != was.y || box.width != was.width
			|| box.height != was.height) {
		view_move_resize(view, (struct wlr_box){ box.x, box.y, box.width, box.height });
	}
}

bool
window_memory_quiet(struct view *view)
{
	return view->place_quiet && view->workspace != server.workspaces.current;
}

/* ---------------------------------------------------------------- start and end */

#if HAVE_TAG
static struct wl_listener set_tag;

static void
handle_set_tag(struct wl_listener *listener, void *data)
{
	const struct wlr_xdg_toplevel_tag_manager_v1_set_tag_event *event = data;
	struct view *view = event->toplevel->base->data;
	if (view && event->tag) {
		xstrdup_replace(view->place_tag, event->tag);
	}
}
#endif

void
window_memory_init(void)
{
	wl_list_init(&mem.screens);
	mem.started = time(NULL);
	read_settings();
	forget_if_asked();
	if (!mem.ready) {
		read_places();
	}
#if HAVE_TAG
	struct wlr_xdg_toplevel_tag_manager_v1 *tags =
		wlr_xdg_toplevel_tag_manager_v1_create(server.wl_display, 1);
	if (tags) {
		set_tag.notify = handle_set_tag;
		wl_signal_add(&tags->events.set_tag, &set_tag);
	}
#endif
	xdg_sessions_init();
	wlr_log(WLR_INFO, "firebox: window places %s, %d kept",
		mem.settings.remember ? "on" : "off", mem.places.count);
}

void
window_memory_reconfigure(void)
{
	read_settings();
	forget_if_asked();
}

void
window_memory_finish(void)
{
	if (mem.timer) {
		wl_event_source_remove(mem.timer);
		mem.timer = NULL;
	}
	wait_for_writer();
	mem.finishing = true;
	save_now();
#if HAVE_TAG
	if (set_tag.notify) {
		wl_list_remove(&set_tag.link);
		set_tag.notify = NULL;
	}
#endif
	xdg_sessions_finish();
}

struct places *
window_memory_places(void)
{
	return mem.settings.remember && mem.ready ? &mem.places : NULL;
}
