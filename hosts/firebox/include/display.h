/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_DISPLAY_H
#define FIREBOX_DISPLAY_H

/*
 * Firebox: HDR, and smarter full screen (variable refresh and tearing by game).
 *
 * What you chose is in ~/.config/hearth/firebox-display.conf (hearth-screens writes it, from Settings; see
 * display-policy.h). A change that waits for "Keep these settings?" is in $XDG_RUNTIME_DIR/firebox-display.try with a
 * time it ends: Firebox itself goes back then, whatever happened to Settings. What's really on right now is in
 * $XDG_RUNTIME_DIR/firebox-display.json.
 */
#include <stdbool.h>

struct output;
struct view;

void display_init(void);
void display_reconfigure(void);
void display_finish(void);

/* The settings say HDR for this screen, it can, and it hasn't failed */
bool display_wants_hdr(struct output *output);
/* The screen's drawing follows its HDR state being put on or taken off (output_enable_hdr) */
void display_hdr_changed(struct output *output, bool on);
/* The test suite's pretend HDR screen: no HDR signal is sent to it */
bool display_is_pretend(struct output *output);
bool display_screen_has_hdr(struct output *output);

/* A new screen, before its first picture */
void display_output_new(struct output *output);
/* Its first picture went through, or not: then HDR goes off and it's tried again */
void display_output_first_commit(struct output *output, bool committed);
/* A frame couldn't be shown */
void display_frame_failed(struct output *output);
void display_frame_shown(struct output *output);

/* Which window is full screen changed (or what's over it): variable refresh follows */
void display_update_full_screen(void);
bool display_wants_tearing(struct output *output);

/* color-management-v1 is only shown to apps once a screen has HDR on */
bool display_shows_color_manager(void);

#endif /* FIREBOX_DISPLAY_H */
