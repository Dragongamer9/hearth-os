// SPDX-License-Identifier: GPL-2.0-only
/*
 * Switching desktops with the fingers (see desktop-swipe.h). Without an
 * animation the switch happens when the fingers are lifted.
 */
#include "desktop-swipe.h"
#include <wayland-server-core.h>
#include "labwc.h"
#include "workspaces.h"

static bool swiping;
static double at;

bool
desktop_swipe_begin(void)
{
	swiping = wl_list_length(&server.workspaces.all) > 1;
	at = 0;
	return swiping;
}

void
desktop_swipe_update(double progress)
{
	if (swiping) {
		at = progress < -1 ? -1 : progress > 1 ? 1 : progress;
	}
}

void
desktop_swipe_end(bool commit)
{
	if (!swiping) {
		return;
	}
	swiping = false;
	if (!commit || at == 0 || !server.workspaces.current) {
		return;
	}
	struct workspace *target = workspaces_find(server.workspaces.current,
		at > 0 ? "right" : "left", /* wrap */ false);
	if (target) {
		workspaces_switch_to(target, /* update_focus */ true);
	}
}
