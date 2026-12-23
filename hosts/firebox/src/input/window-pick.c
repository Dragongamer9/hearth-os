// SPDX-License-Identifier: GPL-2.0-only
/*
 * "Click the window that isn't responding" (Mantel's ForceClose.qml, Ctrl+Alt+
 * Esc). hearth-gestures asks with SIGUSR1: the pointer becomes a cross, and the
 * next click tells Mantel which window it was on and which program that window
 * belongs to. A right click, Esc, a click beside every window, half a minute or
 * the same signal again stops it. Nothing is closed here: Mantel asks first.
 */
#include "input/window-pick.h"
#include <glib.h>
#include <linux/input-event-codes.h>
#include <unistd.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include "action.h"
#include "common/list.h"
#include "common/spawn.h"
#include "config/keybind.h"
#include "config/rcxml.h"
#include "input/cursor.h"
#include "input/keyboard.h"
#include "labwc.h"
#include "session-lock.h"
#include "view.h"

#define ASK_MS 30000

static struct wl_event_source *timer;

/* the button or Esc that ended it: its release ends here too */
static uint32_t ended_button;
static uint32_t ended_key;
static bool key_down;

void
window_pick_add_key(void)
{
	struct keybind *key = keybind_create("C-A-Escape");
	if (!key) {
		return;
	}
	struct keybind *other;
	wl_list_for_each(other, &rc.keybinds, link) {
		if (other != key && keybind_the_same(other, key)) {
			wl_list_remove(&key->link);
			keybind_destroy(key);
			return;
		}
	}
	struct action *action = action_create("Execute");
	action_arg_add_str(action, "command", "hearth-mantel-ipc call forceclose start");
	wl_list_append(&key->actions, &action->link);
}

static void
add_text(GString *json, const char *text)
{
	g_string_append_c(json, '"');
	/* an app can call its window anything */
	char *valid = g_utf8_make_valid(text ? text : "", -1);
	for (const char *p = valid; *p; p++) {
		unsigned char c = *p;
		if (c == '"' || c == '\\') {
			g_string_append_c(json, '\\');
			g_string_append_c(json, c);
		} else if (c < 0x20 || c == 0x7f) {
			g_string_append_printf(json, "\\u%04x", c);
		} else {
			g_string_append_c(json, c);
		}
	}
	g_free(valid);
	g_string_append_c(json, '"');
}

static void
tell(struct view *view)
{
	GString *json = g_string_new(NULL);
	pid_t pid = view && view->impl->get_pid ? view->impl->get_pid(view) : 0;
	if (pid > 0 && pid != getpid()) {
		g_string_printf(json, "{\"id\":\"pid:%d\",\"pid\":%d,\"appId\":", (int)pid, (int)pid);
		add_text(json, view->app_id);
		g_string_append(json, ",\"title\":");
		add_text(json, view->title);
		g_string_append_c(json, '}');
	} else {
		g_string_append(json, "{\"cancel\":true}");
	}
	char *quoted = g_shell_quote(json->str);
	char *command = g_strdup_printf("hearth-mantel-ipc call forceclose picked %s", quoted);
	wlr_log(WLR_INFO, "firebox: picked a window: %s", view ? "yes" : "no");
	spawn_async_no_shell(command);
	g_free(command);
	g_free(quoted);
	g_string_free(json, TRUE);
}

static void
stop(void)
{
	if (timer) {
		wl_event_source_remove(timer);
		timer = NULL;
	}
	if (server.input_mode == LAB_INPUT_STATE_PICK) {
		seat_focus_override_end(&server.seat, /*restore_focus*/ true);
	}
}

static int
waited(void *data)
{
	window_pick_cancel();
	return 0;
}

void
window_pick_cancel(void)
{
	if (server.input_mode == LAB_INPUT_STATE_PICK) {
		stop();
		tell(NULL);
	}
}

void
window_pick_toggle(void)
{
	if (server.input_mode == LAB_INPUT_STATE_PICK) {
		window_pick_cancel();
		return;
	}
	if (server.input_mode != LAB_INPUT_STATE_PASSTHROUGH
			|| server.session_lock_manager->locked || server.seat.drag.active) {
		tell(NULL);
		return;
	}
	timer = wl_event_loop_add_timer(server.wl_event_loop, waited, NULL);
	if (!timer) {
		tell(NULL);
		return;
	}
	wl_event_source_timer_update(timer, ASK_MS);
	seat_focus_override_begin(&server.seat, LAB_INPUT_STATE_PICK, LAB_CURSOR_CROSS);
}

bool
window_pick_button(uint32_t button, bool pressed)
{
	if (!pressed && ended_button && button == ended_button) {
		ended_button = 0;
		return true;
	}
	if (server.input_mode != LAB_INPUT_STATE_PICK) {
		return false;
	}
	if (!pressed) {
		/* a button held since before it was asked */
		return false;
	}
	struct view *view = NULL;
	if (button == BTN_LEFT) {
		view = get_cursor_context().view;
	}
	ended_button = button;
	stop();
	tell(view);
	return true;
}

bool
window_pick_key(struct keyboard *keyboard, struct wlr_keyboard_key_event *event)
{
	bool pressed = event->state == WL_KEYBOARD_KEY_STATE_PRESSED;
	if (key_down && event->keycode == ended_key) {
		key_down = pressed;
		return true;
	}
	if (server.input_mode != LAB_INPUT_STATE_PICK || !pressed
			|| !keyboard->wlr_keyboard->xkb_state
			|| xkb_state_key_get_one_sym(keyboard->wlr_keyboard->xkb_state,
				event->keycode + 8) != XKB_KEY_Escape) {
		return false;
	}
	key_down = true;
	ended_key = event->keycode;
	window_pick_cancel();
	return true;
}
