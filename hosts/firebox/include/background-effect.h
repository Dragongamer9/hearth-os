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
 * Hearth Pilot's own panels (layer-shell namespaces hearth-pilot-steps, -gets and -ask) get the same glass, rounded to
 * their own corner, without asking; any other layer surface only when it asks (ext-background-effect-v1). Called on
 * each commit of a layer surface. background_effect_layer_radius gives the corner, or -1 for a name that gets none.
 */
void background_effect_auto_layer(struct wlr_surface *surface, const char *namespace);
int background_effect_layer_radius(const char *namespace);
/*
 * Windows that bring their own frame (firebox.conf own_frames=<app id>, written by Mantel for its own windows): Firebox
 * draws no title bar or border for them (view_wants_decorations).
 */
bool background_effect_own_frame(const char *app_id);

#endif /* FIREBOX_BACKGROUND_EFFECT_H */
