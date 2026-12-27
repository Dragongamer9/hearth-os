/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Firebox (Hearth's compositor, based on labwc): ext-background-effect-v1, the standard way for a window, a panel or
 * a pop-up to ask for the blur behind it (Mantel's Liquid Glass, Hearth's apps, any app that asks). Drawn by SceneFX.
 */
#ifndef FIREBOX_BACKGROUND_EFFECT_H
#define FIREBOX_BACKGROUND_EFFECT_H

#include <stdbool.h>

/* Starts the protocol and reads the blur strength (FIREBOX_BLUR, or firebox.conf in labwc's config folder). */
void background_effect_init(void);
/* Reads the strength again (firebox --reconfigure, the same as labwc's) and applies it to every surface live. */
void background_effect_reconfigure(void);
void background_effect_finish(void);
/*
 * Liquid Glass for Hearth's own app windows (the owner, Dec 12, 2026: "need the full see-through like liquid glass, so
 * one app can see the other app behind it"): a window whose app id starts with "hearth-" (firebox.conf's apps=, or
 * FIREBOX_APPS) and whose picture has see-through pixels (a buffer with alpha, not wholly opaque) gets the blur behind
 * it (square, or window_radius= in firebox.conf), without asking. Called on each commit of a toplevel's surface.
 */
struct wlr_surface;
void background_effect_auto(struct wlr_surface *surface, const char *app_id);
/*
 * Round corners for those same windows (firebox.conf window_radius=, written by Mantel for a theme whose windows are
 * round): the window's own picture is cut round, and the blur behind it. `square`: maximized, tiled, full screen.
 */
void background_effect_round(struct wlr_surface *surface, const char *app_id, bool square);
/*
 * Windows that bring their own frame (firebox.conf own_frames=<app id>, written by Mantel for its own windows): Firebox
 * draws no title bar or border for them (view_wants_decorations).
 */
bool background_effect_own_frame(const char *app_id);

#endif /* FIREBOX_BACKGROUND_EFFECT_H */
