// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's typing help (Settings > Accessibility > Typing and the mouse):
 *   - sticky keys: tap Shift, Ctrl, Alt or Super, then the other key; tapped
 *     twice it stays until tapped again
 *   - slow keys: a key counts only when held a moment
 *   - bounce keys: a key pressed again straight away is ignored
 *   - toggle keys: a sound for Caps, Num and Scroll Lock
 *   - mouse keys: the number pad moves and clicks the pointer
 * The settings are KDE's own file (~/.config/kaccessrc), so they're the same
 * on every desktop. Nothing here runs, and no timer exists, while all are off.
 *
 * Sticky modifiers are kept here and added to what apps and shortcuts are told
 * (keyboard.c), never put in the keyboard's own state: a keyboard group writes
 * that again on every change.
 */
#define _POSIX_C_SOURCE 200809L
#include "input/access-keys.h"
#include <linux/input-event-codes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <time.h>
#include <wayland-server-core.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include "common/macros.h"
#include "common/spawn.h"
#include "input/cursor.h"
#include "input/keyboard.h"
#include "labwc.h"

#define SOUND "pw-play /usr/share/sounds/freedesktop/stereo/message.oga"

static struct {
	bool sticky, latch, auto_off, sticky_beep;
	bool toggle_beep;
	bool bounce, slow, mouse;
	int bounce_ms, slow_ms, mouse_speed;
} set;

/* sticky keys */
static uint32_t once;            /* for the next key */
static uint32_t locked;          /* until tapped again */
static uint32_t down;            /* modifiers held now */
static uint32_t used;            /* of those, held together with another key */
static bool sticky_paused;       /* "turn off when two keys are held together" */
static bool once_used;           /* a key took "once"; dropped when it's let go */
static uint32_t once_key;

/* keys whose press stopped here, so their release does too */
static bool dropped[KEY_CNT];
static uint32_t released_at[KEY_CNT];
static bool released_once[KEY_CNT];

/* slow keys: the key that isn't held long enough yet */
static struct wl_event_source *slow_timer;
static struct keyboard *slow_keyboard;
static uint32_t slow_key;

/* mouse keys */
static struct wl_event_source *mouse_timer;
static uint32_t mouse_held;      /* bits of dirs[] */
static int mouse_steps;
static uint32_t mouse_button = BTN_LEFT;
static bool mouse_dragging;

static const struct {
	uint32_t key;
	int x, y;
} dirs[] = {
	{ KEY_KP7, -1, -1 }, { KEY_KP8, 0, -1 }, { KEY_KP9, 1, -1 },
	{ KEY_KP4, -1, 0 }, { KEY_KP6, 1, 0 },
	{ KEY_KP1, -1, 1 }, { KEY_KP2, 0, 1 }, { KEY_KP3, 1, 1 },
};

static uint32_t
now_ms(void)
{
	struct timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return (uint32_t)(t.tv_sec * 1000 + t.tv_nsec / 1000000);
}

/* ---------------------------------------------------------------- settings */

static bool
truth(const char *v)
{
	return !strcasecmp(v, "true") || !strcmp(v, "1");
}

static int
number(const char *v, int low, int high)
{
	int n = atoi(v);
	return n < low ? low : n > high ? high : n;
}

static void
read_settings(void)
{
	memset(&set, 0, sizeof(set));
	set.latch = true;
	set.sticky_beep = true;
	set.bounce_ms = 500;
	set.slow_ms = 500;
	set.mouse_speed = 30;

	char file[4096];
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(file, sizeof(file), "%s/kaccessrc", xdg);
	} else {
		snprintf(file, sizeof(file), "%s/.config/kaccessrc", home ? home : "");
	}
	FILE *f = fopen(file, "r");
	if (!f) {
		return;
	}
	char line[512], group[64] = "";
	while (fgets(line, sizeof(line), f)) {
		char key[64], value[64];
		if (sscanf(line, " [%63[^]]]", group) == 1) {
			continue;
		}
		if (sscanf(line, " %63[A-Za-z] = %63s", key, value) != 2) {
			continue;
		}
		if (!strcmp(group, "Keyboard")) {
			if (!strcmp(key, "StickyKeys")) {
				set.sticky = truth(value);
			} else if (!strcmp(key, "StickyKeysLatch")) {
				set.latch = truth(value);
			} else if (!strcmp(key, "StickyKeysAutoOff")) {
				set.auto_off = truth(value);
			} else if (!strcmp(key, "StickyKeysBeep")) {
				set.sticky_beep = truth(value);
			} else if (!strcmp(key, "ToggleKeysBeep")) {
				set.toggle_beep = truth(value);
			} else if (!strcmp(key, "BounceKeys")) {
				set.bounce = truth(value);
			} else if (!strcmp(key, "BounceKeysDelay")) {
				set.bounce_ms = number(value, 50, 5000);
			} else if (!strcmp(key, "SlowKeys")) {
				set.slow = truth(value);
			} else if (!strcmp(key, "SlowKeysDelay")) {
				set.slow_ms = number(value, 50, 5000);
			}
		} else if (!strcmp(group, "Mouse")) {
			if (!strcmp(key, "MouseKeys")) {
				set.mouse = truth(value);
			} else if (!strcmp(key, "MKMaxSpeed")) {
				set.mouse_speed = number(value, 1, 100);
			}
		}
	}
	fclose(f);
}

static void
stop_slow(void)
{
	if (slow_timer) {
		wl_event_source_remove(slow_timer);
		slow_timer = NULL;
	}
	slow_keyboard = NULL;
}

static void
stop_mouse(void)
{
	mouse_held = 0;
	mouse_steps = 0;
	if (mouse_timer) {
		wl_event_source_remove(mouse_timer);
		mouse_timer = NULL;
	}
}

static void
let_go(void)
{
	if (mouse_dragging) {
		mouse_dragging = false;
		cursor_emulate_button(&server.seat, mouse_button,
			WL_POINTER_BUTTON_STATE_RELEASED, now_ms());
	}
}

void
access_keys_reload(void)
{
	bool was_sticky = set.sticky, was_mouse = set.mouse;
	read_settings();
	if (!set.sticky || !was_sticky) {
		once = locked = used = 0;
		once_used = false;
		sticky_paused = false;
	}
	if (!set.latch) {
		locked = 0;
	}
	if (!set.slow) {
		stop_slow();
	}
	if (!set.mouse && was_mouse) {
		stop_mouse();
		let_go();
	}
	if (set.sticky || set.slow || set.bounce || set.mouse || set.toggle_beep) {
		wlr_log(WLR_INFO, "firebox: typing help:%s%s%s%s%s",
			set.sticky ? " sticky" : "", set.slow ? " slow" : "",
			set.bounce ? " bounce" : "", set.toggle_beep ? " toggle" : "",
			set.mouse ? " mouse" : "");
	}
}

void
access_keys_forget(struct keyboard *keyboard)
{
	if (slow_keyboard == keyboard) {
		stop_slow();
	}
}

/* ------------------------------------------------------------------ sticky */

uint32_t
access_keys_modifiers(void)
{
	return once | locked;
}

static xkb_keysym_t
sym_of(struct keyboard *keyboard, uint32_t key)
{
	return keyboard->wlr_keyboard->xkb_state
		? xkb_state_key_get_one_sym(keyboard->wlr_keyboard->xkb_state, key + 8)
		: XKB_KEY_NoSymbol;
}

static uint32_t
modifier_of(xkb_keysym_t sym)
{
	switch (sym) {
	case XKB_KEY_Shift_L: case XKB_KEY_Shift_R:
		return WLR_MODIFIER_SHIFT;
	case XKB_KEY_Control_L: case XKB_KEY_Control_R:
		return WLR_MODIFIER_CTRL;
	case XKB_KEY_Alt_L: case XKB_KEY_Alt_R:
	case XKB_KEY_Meta_L: case XKB_KEY_Meta_R:
		return WLR_MODIFIER_ALT;
	case XKB_KEY_Super_L: case XKB_KEY_Super_R:
		return WLR_MODIFIER_LOGO;
	case XKB_KEY_ISO_Level3_Shift:
		return WLR_MODIFIER_MOD5;
	default:
		return 0;
	}
}

static void
beep(bool wanted)
{
	if (wanted) {
		spawn_async_no_shell(SOUND);
	}
}

/* A modifier was let go: tapped alone it now waits for the next key */
static void
tapped(struct keyboard *keyboard, uint32_t modifier)
{
	if (modifier == WLR_MODIFIER_LOGO && (once & modifier)) {
		/* Super twice is the app menu (its bind just ran), not a lock */
		once &= ~modifier;
	} else if (locked & modifier) {
		locked &= ~modifier;
	} else if (once & modifier) {
		once &= ~modifier;
		if (set.latch) {
			locked |= modifier;
		}
	} else {
		once |= modifier;
	}
	once_used = false;
	beep(set.sticky_beep);
	keyboard_send_modifiers(keyboard);
}

static void
drop_once(struct keyboard *keyboard)
{
	once_used = false;
	if (once) {
		once = 0;
		keyboard_send_modifiers(keyboard);
	}
}

/* ------------------------------------------------------------------- mouse */

static int
move_pointer(void *data)
{
	int x = 0, y = 0;
	for (size_t i = 0; i < ARRAY_SIZE(dirs); i++) {
		if (mouse_held & (1u << i)) {
			x += dirs[i].x;
			y += dirs[i].y;
		}
	}
	/* a pixel at a time at first, then up to the speed over half a second */
	mouse_steps++;
	double most = 1.0 + set.mouse_speed * 0.4;
	double by = mouse_steps < 4 ? 1.0 : 1.0 + (most - 1.0) * mouse_steps / 32.0;
	if (by > most) {
		by = most;
	}
	if (x || y) {
		cursor_emulate_move(&server.seat, NULL, (x > 0) * by - (x < 0) * by,
			(y > 0) * by - (y < 0) * by, now_ms());
	}
	if (mouse_timer) {
		wl_event_source_timer_update(mouse_timer, 16);
	}
	return 0;
}

static void
click(int times)
{
	let_go();
	for (int i = 0; i < times; i++) {
		cursor_emulate_button(&server.seat, mouse_button,
			WL_POINTER_BUTTON_STATE_PRESSED, now_ms());
		cursor_emulate_button(&server.seat, mouse_button,
			WL_POINTER_BUTTON_STATE_RELEASED, now_ms());
	}
}

static bool
mouse_key(uint32_t key, bool pressed)
{
	for (size_t i = 0; i < ARRAY_SIZE(dirs); i++) {
		if (dirs[i].key != key) {
			continue;
		}
		if (!pressed) {
			mouse_held &= ~(1u << i);
			if (!mouse_held) {
				stop_mouse();
			}
			return true;
		}
		mouse_held |= 1u << i;
		if (!mouse_timer) {
			mouse_timer = wl_event_loop_add_timer(
				server.wl_event_loop, move_pointer, NULL);
			move_pointer(NULL);
		}
		return true;
	}
	switch (key) {
	case KEY_KP5:
		if (pressed) {
			click(1);
		}
		return true;
	case KEY_KPPLUS:
		if (pressed) {
			click(2);
		}
		return true;
	case KEY_KPSLASH:
	case KEY_KPASTERISK:
	case KEY_KPMINUS:
		if (pressed) {
			let_go();
			mouse_button = key == KEY_KPSLASH ? BTN_LEFT
				: key == KEY_KPASTERISK ? BTN_MIDDLE : BTN_RIGHT;
		}
		return true;
	case KEY_KP0:
		if (pressed && !mouse_dragging) {
			mouse_dragging = true;
			cursor_emulate_button(&server.seat, mouse_button,
				WL_POINTER_BUTTON_STATE_PRESSED, now_ms());
		}
		return true;
	case KEY_KPDOT:
		if (pressed) {
			let_go();
		}
		return true;
	default:
		return false;
	}
}

/* -------------------------------------------------------------- the filter */

static int
held_long_enough(void *data)
{
	struct keyboard *keyboard = slow_keyboard;
	struct wlr_keyboard_key_event event = {
		.time_msec = now_ms(),
		.keycode = slow_key,
		.update_state = false,
		.state = WL_KEYBOARD_KEY_STATE_PRESSED,
	};
	stop_slow();
	if (keyboard) {
		dropped[event.keycode] = false;
		keyboard_handle_key(keyboard, &event);
	}
	return 0;
}

bool
access_keys_filter(struct keyboard *keyboard, struct wlr_keyboard_key_event *event)
{
	/* keys typed by programs (the on-screen keyboard, wtype) are meant */
	static int programs = -1;
	if (programs < 0) {
		programs = getenv("FIREBOX_ACCESS_TEST") != NULL;
	}
	if ((keyboard->is_virtual && !programs) || event->keycode >= KEY_CNT) {
		return false;
	}

	uint32_t key = event->keycode;
	bool pressed = event->state == WL_KEYBOARD_KEY_STATE_PRESSED;
	if (!pressed && slow_timer && slow_key == key) {
		stop_slow();
	}
	if (!pressed && dropped[key]) {
		dropped[key] = false;
		mouse_key(key, false);
		return true;
	}

	if (!(set.sticky || set.slow || set.bounce || set.mouse || set.toggle_beep)) {
		return false;
	}

	xkb_keysym_t sym = sym_of(keyboard, key);
	uint32_t modifier = modifier_of(sym);

	if (set.bounce) {
		if (pressed && released_once[key]
				&& now_ms() - released_at[key] < (uint32_t)set.bounce_ms) {
			dropped[key] = true;
			return true;
		}
		if (!pressed) {
			/* our own clock: some keyboards' programs send no time */
			released_at[key] = now_ms();
			released_once[key] = true;
		}
	}

	if (set.mouse && pressed && mouse_key(key, true)) {
		dropped[key] = true;
		return true;
	}

	if (pressed && (sym == XKB_KEY_Caps_Lock || sym == XKB_KEY_Num_Lock
			|| sym == XKB_KEY_Scroll_Lock)) {
		beep(set.toggle_beep);
	}

	if (set.slow && pressed && !modifier) {
		/* one at a time: the last key pressed is the one being held */
		stop_slow();
		slow_timer = wl_event_loop_add_timer(server.wl_event_loop,
			held_long_enough, NULL);
		slow_keyboard = keyboard;
		slow_key = key;
		dropped[key] = true;
		wl_event_source_timer_update(slow_timer, set.slow_ms);
		return true;
	}

	if (set.sticky && !sticky_paused) {
		if (modifier && pressed) {
			down |= modifier;
			used &= ~modifier;
		} else if (modifier == WLR_MODIFIER_LOGO && !pressed
				&& (down & modifier) && !(used & modifier)
				&& !(once & modifier)) {
			/* Super tapped once waits for the next key; it doesn't open the app menu */
			keyboard_reset_current_keybind();
		} else if (pressed && once_used) {
			/* the next key, before the first was let go */
			drop_once(keyboard);
		}
	}
	return false;
}

void
access_keys_done(struct keyboard *keyboard, struct wlr_keyboard_key_event *event)
{
	if (!set.sticky || sticky_paused || event->keycode >= KEY_CNT) {
		return;
	}
	uint32_t modifier = modifier_of(sym_of(keyboard, event->keycode));
	bool pressed = event->state == WL_KEYBOARD_KEY_STATE_PRESSED;
	if (modifier && !pressed) {
		bool alone = (down & modifier) && !(used & modifier);
		down &= ~modifier;
		used &= ~modifier;
		if (alone) {
			tapped(keyboard, modifier);
		}
		return;
	}
	if (modifier) {
		return;
	}
	if (pressed) {
		if (down) {
			used |= down;
			if (set.auto_off) {
				/* until the next sign-in or change; the setting stays on */
				sticky_paused = true;
				locked = 0;
				drop_once(keyboard);
				keyboard_send_modifiers(keyboard);
				return;
			}
		}
		if (once) {
			once_used = true;
			once_key = event->keycode;
		}
	} else if (once_used && once_key == event->keycode) {
		drop_once(keyboard);
	}
}
