// SPDX-License-Identifier: GPL-2.0-only
/*
 * Hearth's mouse buttons (Settings > Bluetooth & devices > Mouse): the middle,
 * back, forward and other extra buttons of a mouse as another button, a key or
 * a shortcut, or nothing. The settings are KDE's own (~/.config/kcminputrc
 * [ButtonRebinds][Mouse], hearth-kwin-settings writes them):
 *   ExtraButton1=Key,Ctrl+C    ExtraButton2=MouseButton,274    MiddleButton=Disabled
 * Left and right aren't in the table at all, whatever the file says, so a
 * mouse can always click.
 *
 * Keys come from a keyboard of Firebox's own, made the first time one is
 * needed, with the person's layout: apps and Hearth's shortcuts get them as
 * from any keyboard, and it keeps its own modifiers.
 */
#define _POSIX_C_SOURCE 200809L
#include "input/mouse-buttons.h"
#include <linux/input-event-codes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/interfaces/wlr_keyboard.h>
#include <wlr/types/wlr_keyboard.h>
#include <wlr/types/wlr_keyboard_group.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include <xkbcommon/xkbcommon.h>
#include "common/macros.h"
#include "input/cursor.h"
#include "labwc.h"

enum job_type {
	JOB_NONE = 0,     /* as it is */
	JOB_NOTHING,
	JOB_BUTTON,
	JOB_KEY,
};

struct job {
	enum job_type type;
	uint32_t button;
	uint32_t modifiers;      /* WLR_MODIFIER_* */
	xkb_keysym_t sym;
};

/* 0 is the middle button, N is ExtraButtonN (Qt's names) */
#define SLOTS 25
static struct job jobs[SLOTS];
static bool any;

/* What each button that's down now started, so its release ends the same thing */
static struct held {
	bool used;
	uint32_t button;
	struct job job;
	uint32_t keycode;
} held[8];

static struct wlr_keyboard keys;
static bool keys_made;
static const struct wlr_keyboard_impl keys_impl = {
	.name = "hearth-mouse-buttons",
};

/* A Linux button's slot, as Qt names them; -1 for left, right and unknown ones */
static int
slot_of(uint32_t button)
{
	switch (button) {
	case BTN_LEFT:
	case BTN_RIGHT:
		return -1;
	case BTN_MIDDLE:
		return 0;
	case BTN_SIDE:
	case BTN_BACK:
		return 1;
	case BTN_EXTRA:
	case BTN_FORWARD:
		return 2;
	case BTN_TASK:
		return 3;
	default:
		if (button > BTN_TASK && button - BTN_TASK + 3 < SLOTS) {
			return button - BTN_TASK + 3;
		}
		return -1;
	}
}

/* ---------------------------------------------------------------- settings */

static int
slot_from_name(const char *name)
{
	static const struct {
		const char *name;
		int slot;
	} also[] = {
		{ "MiddleButton", 0 }, { "MidButton", 0 },
		{ "BackButton", 1 }, { "XButton1", 1 },
		{ "ForwardButton", 2 }, { "XButton2", 2 },
		{ "TaskButton", 3 },
	};
	for (size_t i = 0; i < ARRAY_SIZE(also); i++) {
		if (!strcmp(name, also[i].name)) {
			return also[i].slot;
		}
	}
	int n;
	char rest;
	if (sscanf(name, "ExtraButton%d%c", &n, &rest) == 1 && n >= 1 && n < SLOTS) {
		return n;
	}
	return -1;
}

/* Qt's name for a key (what Settings writes) as a keysym */
static xkb_keysym_t
sym_from_name(const char *name)
{
	static const struct {
		const char *name;
		xkb_keysym_t sym;
	} qt[] = {
		{ "Del", XKB_KEY_Delete }, { "Ins", XKB_KEY_Insert },
		{ "PgUp", XKB_KEY_Prior }, { "PgDown", XKB_KEY_Next },
		{ "Esc", XKB_KEY_Escape }, { "Enter", XKB_KEY_KP_Enter },
		{ "Volume Up", XKB_KEY_XF86AudioRaiseVolume },
		{ "Volume Down", XKB_KEY_XF86AudioLowerVolume },
		{ "Volume Mute", XKB_KEY_XF86AudioMute },
		{ "Media Play", XKB_KEY_XF86AudioPlay },
		{ "Media Stop", XKB_KEY_XF86AudioStop },
		{ "Media Next", XKB_KEY_XF86AudioNext },
		{ "Media Previous", XKB_KEY_XF86AudioPrev },
	};
	for (size_t i = 0; i < ARRAY_SIZE(qt); i++) {
		if (!strcasecmp(name, qt[i].name)) {
			return qt[i].sym;
		}
	}
	if (name[0] && !name[1]) {
		char c = name[0];
		return xkb_utf32_to_keysym(c >= 'A' && c <= 'Z' ? c - 'A' + 'a' : c);
	}
	return xkb_keysym_from_name(name, XKB_KEYSYM_CASE_INSENSITIVE);
}

/* "Ctrl+Shift+Tab" */
static bool
parse_keys(const char *text, struct job *job)
{
	static const struct {
		const char *name;
		uint32_t modifier;
	} modifiers[] = {
		{ "Ctrl+", WLR_MODIFIER_CTRL }, { "Alt+", WLR_MODIFIER_ALT },
		{ "Shift+", WLR_MODIFIER_SHIFT }, { "Meta+", WLR_MODIFIER_LOGO },
	};
	bool found = true;
	while (found) {
		found = false;
		for (size_t i = 0; i < ARRAY_SIZE(modifiers); i++) {
			size_t len = strlen(modifiers[i].name);
			if (!strncasecmp(text, modifiers[i].name, len) && text[len]) {
				job->modifiers |= modifiers[i].modifier;
				text += len;
				found = true;
			}
		}
	}
	job->sym = sym_from_name(text);
	return job->sym != XKB_KEY_NoSymbol;
}

static struct job
parse_job(const char *text)
{
	struct job job = {0};
	unsigned int button;
	if (!strcmp(text, "Disabled")) {
		job.type = JOB_NOTHING;
	} else if (sscanf(text, "MouseButton,%u", &button) == 1) {
		if (button >= BTN_LEFT && button <= BTN_TASK) {
			job.type = JOB_BUTTON;
			job.button = button;
		}
	} else if (!strncmp(text, "Key,", 4) && parse_keys(text + 4, &job)) {
		job.type = JOB_KEY;
	}
	if (job.type == JOB_NONE) {
		/* unknown: the button stays as it is */
		wlr_log(WLR_ERROR, "firebox: a mouse button's job isn't known: %s", text);
	}
	return job;
}

void
mouse_buttons_reload(void)
{
	memset(jobs, 0, sizeof(jobs));
	any = false;

	char file[4096];
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(file, sizeof(file), "%s/kcminputrc", xdg);
	} else {
		snprintf(file, sizeof(file), "%s/.config/kcminputrc", home ? home : "");
	}
	FILE *f = fopen(file, "r");
	if (!f) {
		return;
	}
	char line[512];
	bool ours = false;
	int count = 0;
	while (fgets(line, sizeof(line), f)) {
		size_t len = strlen(line);
		while (len && strchr(" \t\r\n", line[len - 1])) {
			line[--len] = '\0';
		}
		const char *text = line + strspn(line, " \t");
		if (*text == '[') {
			ours = !strcmp(text, "[ButtonRebinds][Mouse]");
			continue;
		}
		char *equals = strchr(text, '=');
		if (!ours || !equals) {
			continue;
		}
		*equals = '\0';
		int slot = slot_from_name(text);
		if (slot >= 0) {
			jobs[slot] = parse_job(equals + 1);
			if (jobs[slot].type != JOB_NONE) {
				any = true;
				count++;
			}
		}
	}
	fclose(f);
	if (any) {
		wlr_log(WLR_INFO, "firebox: %d mouse buttons with another job", count);
	}
}

/* -------------------------------------------------------------------- keys */

static bool
find_key(struct xkb_keymap *keymap, xkb_keysym_t sym, xkb_level_index_t level,
		uint32_t *keycode, xkb_layout_index_t *layout)
{
	xkb_layout_index_t layouts = xkb_keymap_num_layouts(keymap);
	for (xkb_layout_index_t l = 0; l < layouts; l++) {
		for (xkb_keycode_t k = xkb_keymap_min_keycode(keymap);
				k <= xkb_keymap_max_keycode(keymap); k++) {
			const xkb_keysym_t *syms;
			if (l >= xkb_keymap_num_layouts_for_key(keymap, k)) {
				continue;
			}
			if (xkb_keymap_key_get_syms_by_level(keymap, k, l, level, &syms) == 1
					&& syms[0] == sym && k >= 8) {
				*keycode = k - 8;
				*layout = l;
				return true;
			}
		}
	}
	return false;
}

static uint32_t
mask_of(struct xkb_keymap *keymap, uint32_t modifiers)
{
	static const struct {
		uint32_t modifier;
		const char *name;
	} names[] = {
		{ WLR_MODIFIER_SHIFT, XKB_MOD_NAME_SHIFT },
		{ WLR_MODIFIER_CTRL, XKB_MOD_NAME_CTRL },
		{ WLR_MODIFIER_ALT, XKB_MOD_NAME_ALT },
		{ WLR_MODIFIER_LOGO, XKB_MOD_NAME_LOGO },
	};
	uint32_t mask = 0;
	for (size_t i = 0; i < ARRAY_SIZE(names); i++) {
		xkb_mod_index_t index = xkb_keymap_mod_get_index(keymap, names[i].name);
		if ((modifiers & names[i].modifier) && index != XKB_MOD_INVALID) {
			mask |= 1u << index;
		}
	}
	return mask;
}

static void
send_key(uint32_t keycode, bool pressed, uint32_t time_msec)
{
	struct wlr_keyboard_key_event event = {
		.time_msec = time_msec,
		.keycode = keycode,
		.update_state = false,
		.state = pressed ? WL_KEYBOARD_KEY_STATE_PRESSED
			: WL_KEYBOARD_KEY_STATE_RELEASED,
	};
	wlr_keyboard_notify_key(&keys, &event);
}

static bool
press_key(struct held *h, uint32_t time_msec)
{
	struct xkb_keymap *keymap = server.seat.keyboard_group->keyboard.keymap;
	uint32_t modifiers = h->job.modifiers;
	xkb_layout_index_t layout = 0;
	if (!find_key(keymap, h->job.sym, 0, &h->keycode, &layout)) {
		/* e.g. the digits of a French keyboard: with Shift */
		if (!find_key(keymap, h->job.sym, 1, &h->keycode, &layout)) {
			return false;
		}
		modifiers |= WLR_MODIFIER_SHIFT;
	}
	if (!keys_made) {
		wlr_keyboard_init(&keys, &keys_impl, keys_impl.name);
		seat_add_virtual_keyboard(&keys);
		keys_made = true;
	}
	if (keys.keymap != keymap) {
		wlr_keyboard_set_keymap(&keys, keymap);
	}
	wlr_keyboard_notify_modifiers(&keys, mask_of(keymap, modifiers), 0,
		keys.modifiers.locked, layout);
	send_key(h->keycode, true, time_msec);
	return true;
}

static void
release_key(struct held *h, uint32_t time_msec)
{
	send_key(h->keycode, false, time_msec);
	for (size_t i = 0; i < ARRAY_SIZE(held); i++) {
		if (held[i].used && held[i].job.type == JOB_KEY) {
			return;       /* another button still holds its key */
		}
	}
	wlr_keyboard_notify_modifiers(&keys, 0, 0, keys.modifiers.locked, 0);
	/* apps go back to what the real keyboard holds */
	wlr_seat_set_keyboard(server.seat.wlr_seat,
		&server.seat.keyboard_group->keyboard);
}

/* ----------------------------------------------------------------- buttons */

bool
mouse_buttons_handle(uint32_t button, bool pressed, uint32_t time_msec)
{
	int slot = slot_of(button);
	if (slot < 0) {
		return false;
	}

	if (!pressed) {
		for (size_t i = 0; i < ARRAY_SIZE(held); i++) {
			if (!held[i].used || held[i].button != button) {
				continue;
			}
			struct held h = held[i];
			held[i].used = false;
			if (h.job.type == JOB_BUTTON) {
				cursor_emulate_button(&server.seat, h.job.button,
					WL_POINTER_BUTTON_STATE_RELEASED, time_msec);
			} else if (h.job.type == JOB_KEY) {
				release_key(&h, time_msec);
			}
			return true;
		}
		return false;
	}

	if (!any || jobs[slot].type == JOB_NONE) {
		return false;
	}
	struct held *h = NULL;
	for (size_t i = 0; i < ARRAY_SIZE(held); i++) {
		if (held[i].used && held[i].button == button) {
			return true;          /* its release never came: still the same press */
		}
		if (!held[i].used && !h) {
			h = &held[i];
		}
	}
	if (!h) {
		return false;
	}
	*h = (struct held){ .button = button, .job = jobs[slot] };
	if (h->job.type == JOB_KEY && !press_key(h, time_msec)) {
		return false;             /* this layout doesn't have the key: the button stays as it is */
	}
	h->used = true;
	if (h->job.type == JOB_BUTTON) {
		cursor_emulate_button(&server.seat, h->job.button,
			WL_POINTER_BUTTON_STATE_PRESSED, time_msec);
	}
	return true;
}
