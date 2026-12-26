/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_SNAP_HOVER_H
#define FIREBOX_SNAP_HOVER_H

struct ssd_button;

/** snap_hover_changed - the pointer is on this title bar button now (NULL: on none) */
void snap_hover_changed(struct ssd_button *button);

/** snap_hover_cancel - a button was pressed: nothing opens until the pointer comes back */
void snap_hover_cancel(void);

/** snap_hover_finish - stop the timer (on exit) */
void snap_hover_finish(void);

#endif /* FIREBOX_SNAP_HOVER_H */
