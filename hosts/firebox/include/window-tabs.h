/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox (Hearth's compositor, based on labwc): windows grouped as tabs along
 * one title bar. See window-tabs.c. While no window is in a group, every one of
 * these returns at once.
 */
#ifndef FIREBOX_WINDOW_TABS_H
#define FIREBOX_WINDOW_TABS_H

#include <stdbool.h>
#include <stdint.h>
#include "config/types.h"

struct cursor_context;
struct ssd;
struct view;

/* Settings changed (firebox --reconfigure): off takes every group apart */
void window_tabs_reconfigure(void);
void window_tabs_finish(void);

/* view joins onto's group (the two make one when onto is in none); its own group comes along */
bool window_tabs_can_join(struct view *onto, struct view *view);
void window_tabs_join(struct view *onto, struct view *view);
/* The window you see leaves its group and stays where it is, a little aside */
void window_tabs_leave(struct view *view);
/* The next (1) or previous (-1) tab */
void window_tabs_step(struct view *view, int direction);

/* ---- hooks: a window's life (view.c, view-impl-common.c, desktop.c) */

/* Brings a hidden tab to the front of its group. Does nothing for other windows. */
void window_tabs_show(struct view *view);
/* The window is closing: the tab beside it, now shown, or NULL */
struct view *window_tabs_closed(struct view *view);
/* The window (un)minimized: which window of the group that's for, and the others with it */
struct view *window_tabs_minimize(struct view *view, bool minimized);
void window_tabs_minimized(struct view *view);
/* The window was moved, sized, snapped, sent to a desktop...: the hidden tabs follow */
void window_tabs_frame_changed(struct view *view);
void window_tabs_title_changed(struct view *view);
void window_tabs_committed(struct view *view);
/* The title bar a grouped window has, whatever it wanted for itself */
enum lab_ssd_mode window_tabs_ssd_mode(struct view *view, enum lab_ssd_mode mode);

/* ---- hooks: the title bar (ssd-titlebar.c) */
void window_tabs_draw(struct ssd *ssd);
void window_tabs_strip_free(struct ssd *ssd);

/* ---- hooks: the mouse (cursor.c, interactive.c) */

/* True: the press was on a tab, and is done. Can change ctx (a right click shows its tab first). */
bool window_tabs_press(struct cursor_context *ctx, uint32_t button);
bool window_tabs_motion(void);
void window_tabs_release(void);
/* While a window is dragged; the one it would be grouped with when it's let go now; and the end of it */
void window_tabs_drag_over(struct view *view);
struct view *window_tabs_drop_target(struct view *view);
void window_tabs_drag_end(struct view *view);

#endif /* FIREBOX_WINDOW_TABS_H */
