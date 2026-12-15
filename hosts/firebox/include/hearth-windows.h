/* SPDX-License-Identifier: GPL-2.0-only */
/* Firebox: where each window is, for Hearth Pilot (src/hearth-windows.c). */
#ifndef HEARTH_WINDOWS_H
#define HEARTH_WINDOWS_H

/* Something about the windows changed (moved, sized, shown, hidden, focused, renamed): the file is written again a
 * tenth of a second later, once, however many changes came in between. */
void hearth_windows_changed(void);

#endif
