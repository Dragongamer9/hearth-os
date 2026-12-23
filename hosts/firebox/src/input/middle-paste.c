// SPDX-License-Identifier: GPL-2.0-only
/*
 * Paste with the middle button (Settings > Bluetooth & devices > Mouse &
 * touchpad), on or off at once. The setting is KDE's own (~/.config/kwinrc
 * [Wayland] EnablePrimarySelection, hearth-kwin-settings writes it), on unless
 * it says otherwise. Off: no selection is kept, so there's nothing to paste,
 * for Wayland apps and between them and X11 ones. (Two X11 apps have a
 * selection of their own that a compositor never sees.)
 */
#include "input/middle-paste.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <wlr/types/wlr_primary_selection.h>
#include <wlr/types/wlr_seat.h>
#include <wlr/util/log.h>
#include "labwc.h"

static bool on = true;

bool
middle_paste_on(void)
{
	return on;
}

static bool
read_setting(void)
{
	char path[4096], line[512], group[64] = "";
	const char *xdg = getenv("XDG_CONFIG_HOME"), *home = getenv("HOME");
	if (xdg && *xdg) {
		snprintf(path, sizeof(path), "%s/kwinrc", xdg);
	} else {
		snprintf(path, sizeof(path), "%s/.config/kwinrc", home ? home : "");
	}
	FILE *f = fopen(path, "r");
	if (!f) {
		return true;
	}
	bool wanted = true;
	while (fgets(line, sizeof(line), f)) {
		char value[16];
		if (sscanf(line, " [%63[^]]]", group) == 1) {
			continue;
		}
		if (!strcmp(group, "Wayland")
				&& sscanf(line, " EnablePrimarySelection = %15s", value) == 1) {
			wanted = strcasecmp(value, "false") && strcmp(value, "0");
		}
	}
	fclose(f);
	return wanted;
}

void
middle_paste_reload(void)
{
	bool was = on;
	on = read_setting();
	if (was != on) {
		wlr_log(WLR_INFO, "firebox: middle-click paste %s", on ? "on" : "off");
	}
	if (!on && server.seat.wlr_seat->primary_selection_source) {
		wlr_seat_set_primary_selection(server.seat.wlr_seat, NULL,
			wl_display_next_serial(server.wl_display));
	}
}
