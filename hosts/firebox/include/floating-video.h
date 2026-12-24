/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox (Hearth's compositor, based on labwc): "Float on top as a small video" (picture in picture).
 *
 * Any window becomes a small one in a corner, over the others and on every desktop, and goes back to exactly how it
 * was (ToggleFloatingVideo). Dragged, it settles in the nearest corner. A browser's own picture-in-picture window is
 * one from the moment it opens.
 */
#ifndef FIREBOX_FLOATING_VIDEO_H
#define FIREBOX_FLOATING_VIDEO_H

#include <stdbool.h>

struct view;

void floating_video_toggle(struct view *view);
/* The window opened, or its title changed: a browser's picture-in-picture window becomes a small video by itself */
void floating_video_check(struct view *view);
/* The person let go of it after moving it */
void floating_video_dropped(struct view *view);
/* It was moved or resized: a new size stays in its corner */
void floating_video_moved(struct view *view);
/*
 * It's about to be maximized or snapped: from here on a normal window again. True when it was a small video; its
 * natural geometry is then the one from before.
 */
bool floating_video_forget(struct view *view);
void floating_video_destroy(struct view *view);

#endif /* FIREBOX_FLOATING_VIDEO_H */
