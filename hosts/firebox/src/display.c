// SPDX-License-Identifier: GPL-2.0-only
/* Firebox: HDR, and smarter full screen. See display.h. */
#define _POSIX_C_SOURCE 200809L
#include "display.h"
#include <errno.h>
#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/backend/headless.h>
#include <wlr/config.h>
#include <wlr/types/wlr_content_type_v1.h>
#include <wlr/types/wlr_output.h>
#include <wlr/util/log.h>
#if WLR_HAS_SESSION
	#include <wlr/backend/session.h>
#endif
#include <scenefx/render/fx_renderer/fx_hdr.h>
#include <scenefx/types/wlr_scene.h>
#include "common/scene-helpers.h"
#include "common/spawn.h"
#include "config/rcxml.h"
#include "display-policy.h"
#include "labwc.h"
#include "output.h"
#include "view.h"

#define FAILS_BEFORE_OFF 3
#define SEEN_MAX 16
#define STARTING_MS 20000

static struct {
	struct display_policy policy;     /* in use: what's kept, or a trial over it */
	struct wl_event_source *trial;    /* its end */
	struct wl_event_source *starting; /* the start with HDR went well */
	struct wlr_content_type_manager_v1 *content_type;
	bool color_shown;                 /* stays so for the rest of the sign-in: apps may be using it */
	bool blocked;                     /* the last start with HDR never got going: off until it's chosen again */
	bool pretend;                     /* FIREBOX_HDR_TEST=1 */
	GPtrArray *seen;                  /* games that were full screen this sign-in */
	char *state;                      /* the state file as it was last written */
} display;

/* ------------------------------------------------------------------ files */

static char *
runtime_file(const char *name)
{
	const char *dir = getenv("XDG_RUNTIME_DIR");
	return dir && *dir ? g_strdup_printf("%s/%s", dir, name) : NULL;
}

static char *
starting_file(void)
{
	return g_build_filename(g_get_user_state_dir(), "hearth", "firebox-hdr-starting", NULL);
}

static bool
read_policy(const char *path, struct display_policy *policy)
{
	FILE *f = path ? fopen(path, "r") : NULL;
	if (!f) {
		return false;
	}
	char line[512];
	while (fgets(line, sizeof(line), f)) {
		policy_read_line(policy, line);
	}
	fclose(f);
	return true;
}

static int
handle_trial_over(void *data)
{
	wlr_log(WLR_INFO, "firebox: the display change wasn't kept: going back");
	display_reconfigure();
	return 0;
}

static void
read_policies(void)
{
	policy_init(&display.policy);
	char *kept = g_build_filename(g_get_user_config_dir(), "hearth", "firebox-display.conf", NULL);
	read_policy(kept, &display.policy);
	display.policy.until = 0;
	g_free(kept);

	/* a trial has every screen and choice in it, so it stands alone */
	char *try = runtime_file("firebox-display.try");
	struct display_policy trial;
	policy_init(&trial);
	long left = 0;
	if (read_policy(try, &trial)) {
		left = trial.until - (long)time(NULL);
		if (left > 0 && left <= 60) {
			display.policy = trial;
		} else {
			unlink(try);
			left = 0;
		}
	}
	g_free(try);
	wl_event_source_timer_update(display.trial, left > 0 ? left * 1000 : 0);
}

static void
json_string(GString *out, const char *s)
{
	g_string_append_c(out, '"');
	char *valid = g_utf8_make_valid(s ? s : "", -1);
	for (const char *c = valid; *c; c++) {
		if (*c == '"' || *c == '\\') {
			g_string_append_c(out, '\\');
		}
		if ((unsigned char)*c >= 0x20) {
			g_string_append_c(out, *c);
		}
	}
	g_free(valid);
	g_string_append_c(out, '"');
}

static bool
can_vrr(struct output *output)
{
	return output->wlr_output->adaptive_sync_supported;
}

static const char *
hdr_word(struct output *output)
{
	if (output->hdr_on) {
		return "on";
	}
	if (!display_screen_has_hdr(output)) {
		return "screen-cant";
	}
	if (!fx_renderer_hdr_supported(server.renderer, server.allocator)) {
		return "graphics-cant";
	}
	if (display.blocked) {
		return "blocked";
	}
	return output->hdr_failed ? "failed" : "off";
}

/* Written only when something in it changed */
static void
write_state(void)
{
	char *path = runtime_file("firebox-display.json");
	if (!path) {
		return;
	}
	GString *s = g_string_new(NULL);
	g_string_append_printf(s, "{\"pid\": %d, \"rev\": ", getpid());
	json_string(s, display.policy.rev);
	g_string_append_printf(s, ", \"trial\": %s, \"tearing\": %s, \"screens\": {",
		display.policy.until ? "true" : "false", display.policy.tearing ? "true" : "false");
	struct output *output;
	bool first = true;
	wl_list_for_each_reverse(output, &server.outputs, link) {
		const struct policy_screen *screen =
			policy_screen(&display.policy, output->wlr_output->name);
		static const char *const vrr[] = { "automatic", "never", "always" };
		g_string_append(s, first ? "" : ", ");
		first = false;
		json_string(s, output->wlr_output->name);
		g_string_append_printf(s, ": {\"hdr\": \"%s\", \"sdr\": %d, \"vrrCan\": %s, "
			"\"vrr\": \"%s\", \"vrrNow\": %s, \"vrrWanted\": %s, \"game\": ",
			hdr_word(output), screen ? screen->sdr : POLICY_SDR_NITS,
			can_vrr(output) ? "true" : "false", vrr[screen ? screen->vrr : 0],
			output->wlr_output->adaptive_sync_status == WLR_OUTPUT_ADAPTIVE_SYNC_ENABLED
				? "true" : "false",
			output->vrr_wanted ? "true" : "false");
		json_string(s, output->game);
		g_string_append_c(s, '}');
	}
	g_string_append(s, "}, \"seen\": [");
	for (guint i = 0; i < display.seen->len; i++) {
		const char *const *seen = g_ptr_array_index(display.seen, i);
		g_string_append(s, i ? ", {\"id\": " : "{\"id\": ");
		json_string(s, seen[0]);
		g_string_append(s, ", \"title\": ");
		json_string(s, seen[1]);
		g_string_append_c(s, '}');
	}
	g_string_append(s, "]}\n");

	if (!display.state || strcmp(display.state, s->str)) {
		char *tmp = g_strconcat(path, ".tmp", NULL);
		FILE *f = fopen(tmp, "w");
		if (f) {
			bool ok = fputs(s->str, f) >= 0;
			ok = !fclose(f) && ok;
			if (ok && !rename(tmp, path)) {
				g_free(display.state);
				display.state = g_strdup(s->str);
			}
		}
		g_free(tmp);
	}
	g_string_free(s, TRUE);
	g_free(path);
}

/* ------------------------------------------------------------------ HDR */

bool
display_is_pretend(struct output *output)
{
	return display.pretend && wlr_output_is_headless(output->wlr_output);
}

bool
display_screen_has_hdr(struct output *output)
{
	return display_is_pretend(output)
		|| ((output->wlr_output->supported_primaries & WLR_COLOR_NAMED_PRIMARIES_BT2020)
			&& (output->wlr_output->supported_transfer_functions
				& WLR_COLOR_TRANSFER_FUNCTION_ST2084_PQ));
}

bool
display_wants_hdr(struct output *output)
{
	const struct policy_screen *screen = policy_screen(&display.policy, output->wlr_output->name);
	return screen && screen->hdr && !output->hdr_failed && !display.blocked
		&& display_screen_has_hdr(output)
		&& fx_renderer_hdr_supported(server.renderer, server.allocator);
}

bool
display_shows_color_manager(void)
{
	return display.color_shown;
}

static float
sdr_nits(struct output *output)
{
	const struct policy_screen *screen = policy_screen(&display.policy, output->wlr_output->name);
	return screen ? screen->sdr : POLICY_SDR_NITS;
}

/* Everything on this screen is drawn again */
static void
draw_again(struct output *output)
{
	struct wlr_scene_output *scene_output = output->scene_output;
	if (!scene_output) {
		return;
	}
	pixman_region32_t *pending = &scene_output->WLR_PRIVATE.pending_commit_damage;
	wlr_damage_ring_add_whole(&scene_output->damage_ring);
	pixman_region32_union_rect(pending, pending, 0, 0,
		output->wlr_output->width, output->wlr_output->height);
	wlr_output_schedule_frame(output->wlr_output);
}

void
display_hdr_changed(struct output *output, bool on)
{
	if (!on && !output->hdr_on) {
		return;
	}
	if (on && !fx_output_hdr_set(output->wlr_output, sdr_nits(output))) {
		return;
	}
	if (!on) {
		fx_output_hdr_set(output->wlr_output, 0);
	}
	if (on != output->hdr_on) {
		output->hdr_on = on;
		/* the graphics card's own pointer picture would be shown as if it were HDR: far too bright */
		wlr_output_lock_software_cursors(output->wlr_output, on);
		if (output->scene_output) {
			/* night light moves between the screen's ramps and the drawing */
			output->scene_output->WLR_PRIVATE.gamma_lut_changed = true;
		}
		wlr_log(WLR_INFO, "firebox: HDR %s on %s", on ? "on" : "off", output->wlr_output->name);
	}
	if (on) {
		display.color_shown = true;
	}
	draw_again(output);
}

static bool
session_active(void)
{
#if WLR_HAS_SESSION
	return !server.session || server.session->active;
#else
	return true;
#endif
}

/* The screen or the graphics card didn't take it: off, at once, and said */
static void
hdr_failed(struct output *output)
{
	wlr_log(WLR_ERROR, "firebox: %s didn't take HDR: off", output->wlr_output->name);
	output->hdr_failed = true;
	output->failed_frames = 0;
	output_state_setup_hdr(output, false);
	draw_again(output);
	if (output->scene_output && session_active()) {
		lab_wlr_scene_output_commit(output->scene_output, &output->pending);
	}
	spawn_async_no_shell("notify-send -a Hearth \"HDR is off\" "
		"\"The screen didn't take the HDR picture, so Hearth went back to the normal one. "
		"You can try again in Settings, Display.\"");
	write_state();
}

static void
follow_hdr(struct output *output)
{
	if (!output_is_usable(output)) {
		return;
	}
	bool want = display_wants_hdr(output);
	if (want == output->hdr_on) {
		if (want && fx_output_hdr_get(output->wlr_output) != sdr_nits(output)) {
			fx_output_hdr_set(output->wlr_output, sdr_nits(output));
			draw_again(output);
		}
		return;
	}
	output_state_setup_hdr(output, false);
	draw_again(output);
	if (want && !output->hdr_on) {
		hdr_failed(output);   /* no 10-bit picture */
		return;
	}
	if (session_active()
			&& !lab_wlr_scene_output_commit(output->scene_output, &output->pending) && want) {
		hdr_failed(output);
	}
}

void
display_frame_failed(struct output *output)
{
	if (output->hdr_on && ++output->failed_frames >= FAILS_BEFORE_OFF) {
		hdr_failed(output);
	}
}

void
display_frame_shown(struct output *output)
{
	output->failed_frames = 0;
}

/* ------------------------------------------------------------------ full screen */

static bool
says_game(struct view *view)
{
	return view->surface && display.content_type
		&& wlr_surface_get_content_type_v1(display.content_type, view->surface)
			== WP_CONTENT_TYPE_V1_TYPE_GAME;
}

/* The full-screen window on top of this screen, if one is */
static struct view *
full_screen_view(struct output *output)
{
	struct view *view;
	for_each_view(view, &server.views, LAB_VIEW_CRITERIA_CURRENT_WORKSPACE) {
		if (view->mapped && !view->minimized && (view->outputs & output->id_bit)) {
			return view->fullscreen && view->output == output ? view : NULL;
		}
	}
	return NULL;
}

static void
remember_game(struct view *view)
{
	for (guint i = 0; i < display.seen->len; i++) {
		char **seen = g_ptr_array_index(display.seen, i);
		if (!strcmp(seen[0], view->app_id)) {
			return;
		}
	}
	if (display.seen->len >= SEEN_MAX) {
		g_ptr_array_remove_index(display.seen, 0);
	}
	char **seen = g_new0(char *, 3);
	seen[0] = g_strdup(view->app_id);
	seen[1] = g_strdup(view->title ? view->title : view->app_id);
	g_ptr_array_add(display.seen, seen);
}

static void
follow_full_screen(struct output *output)
{
	struct view *view = full_screen_view(output);
	bool game = view && policy_is_game(&display.policy, view->app_id,
		view->tearing_hint || says_game(view));
	snprintf(output->game, sizeof(output->game), "%s", game && view->app_id ? view->app_id : "");
	if (game && view->app_id && *view->app_id) {
		remember_game(view);
	}

	/* rc.xml's own adaptiveSync (labwc's) decides when someone set it by hand */
	if (rc.adaptive_sync != LAB_ADAPTIVE_SYNC_DISABLED) {
		return;
	}
	output->vrr_wanted = policy_wants_vrr(
		policy_screen(&display.policy, output->wlr_output->name), game);
	bool want = output->vrr_wanted && can_vrr(output) && !output->vrr_failed;
	bool on = output->wlr_output->adaptive_sync_status == WLR_OUTPUT_ADAPTIVE_SYNC_ENABLED;
	if (want == on || !session_active()) {
		return;
	}
	output_enable_adaptive_sync(output, want);
	if (want && !output->pending.adaptive_sync_enabled) {
		output->vrr_failed = true;   /* not again until the settings change */
		return;
	}
	wlr_output_schedule_frame(output->wlr_output);   /* goes with the next picture */
}

void
display_update_full_screen(void)
{
	if (!display.seen) {
		return;   /* stopping */
	}
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (output_is_usable(output)) {
			follow_full_screen(output);
		}
	}
	write_state();
}

bool
display_wants_tearing(struct output *output)
{
	struct view *view = server.active_view;
	return view && view->output == output && view->fullscreen
		&& policy_wants_tearing(&display.policy, view->app_id, true, view->tearing_hint);
}

/* ------------------------------------------------------------------ starting, changing, stopping */

static int
handle_started(void *data)
{
	char *path = starting_file();
	unlink(path);
	g_free(path);
	return 0;
}

/*
 * A start with HDR leaves a mark until it has run for a while. Found at the next start, HDR stays off (your setting
 * is kept), until you choose something for the screens again.
 */
static void
note_starting(void)
{
	char *path = starting_file();
	char *dir = g_path_get_dirname(path);
	if (!g_mkdir_with_parents(dir, 0700)) {
		g_file_set_contents(path, display.policy.rev, -1, NULL);
	}
	g_free(dir);
	g_free(path);
	wl_event_source_timer_update(display.starting, STARTING_MS);
}

static bool
last_start_failed(void)
{
	char *path = starting_file();
	char *rev = NULL;
	bool failed = g_file_get_contents(path, &rev, NULL, NULL) && !strcmp(rev, display.policy.rev);
	if (rev && !failed) {
		unlink(path);
	}
	g_free(rev);
	g_free(path);
	return failed;
}

void
display_init(void)
{
	const char *test = getenv("FIREBOX_HDR_TEST");
	display.pretend = test && *test == '1';
	display.seen = g_ptr_array_new_with_free_func((GDestroyNotify)g_strfreev);
	display.trial = wl_event_loop_add_timer(server.wl_event_loop, handle_trial_over, NULL);
	display.starting = wl_event_loop_add_timer(server.wl_event_loop, handle_started, NULL);
	display.content_type = wlr_content_type_manager_v1_create(server.wl_display, 1);
	read_policies();
	display.blocked = last_start_failed();
	if (display.blocked) {
		wlr_log(WLR_ERROR, "firebox: the last start with HDR didn't finish: HDR stays off");
	}
}

void
display_reconfigure(void)
{
	char rev[sizeof(display.policy.rev)];
	memcpy(rev, display.policy.rev, sizeof(rev));
	read_policies();
	bool changed = strcmp(rev, display.policy.rev) != 0;
	if (changed && display.blocked) {
		display.blocked = false;
		handle_started(NULL);
	}
	struct output *output;
	wl_list_for_each(output, &server.outputs, link) {
		if (changed) {
			output->hdr_failed = false;
			output->vrr_failed = false;
		}
		follow_hdr(output);
	}
	display_update_full_screen();
}

void
display_output_new(struct output *output)
{
	if (display_wants_hdr(output)) {
		note_starting();
	}
}

void
display_output_first_commit(struct output *output, bool committed)
{
	if (!committed && output->hdr_on && session_active()) {
		hdr_failed(output);
	}
	display_update_full_screen();
}

void
display_finish(void)
{
	char *path = runtime_file("firebox-display.json");
	if (path) {
		unlink(path);
	}
	g_free(path);
	if (!display.blocked) {
		handle_started(NULL);
	}
	wl_event_source_remove(display.trial);
	wl_event_source_remove(display.starting);
	g_ptr_array_free(display.seen, TRUE);
	display.seen = NULL;
	g_free(display.state);
	display.state = NULL;
}
