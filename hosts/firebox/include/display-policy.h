/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_DISPLAY_POLICY_H
#define FIREBOX_DISPLAY_POLICY_H

/*
 * Firebox: what each screen and each full-screen game should do (HDR, variable refresh, tearing), as you chose it in
 * Settings. Only decisions, in plain C, so they can be tested without a screen
 * (hearth/display-test/policy-test.c); display.c carries them out.
 */
#include <stdbool.h>

#define POLICY_SCREENS 16
#define POLICY_GAMES 128
#define POLICY_SDR_NITS 203   /* BT.2408's white for ordinary pictures on an HDR screen */

enum policy_vrr {
	POLICY_VRR_GAMES = 0,     /* the default: only while a game is full screen */
	POLICY_VRR_NEVER,
	POLICY_VRR_ALWAYS,
};

enum policy_game {
	POLICY_GAME_AUTO = 0,     /* what the game asks for */
	POLICY_GAME_SMOOTH,       /* never a torn picture */
	POLICY_GAME_FAST,         /* a frame goes to the screen the moment it's ready */
};

struct policy_screen {
	char name[64];
	bool hdr;
	int sdr;                  /* nits */
	enum policy_vrr vrr;
};

struct display_policy {
	char rev[48];             /* which version of the settings this is; told back in the state file */
	long until;               /* a trial's end (seconds since 1970), 0 for kept settings */
	bool tearing;             /* full-screen games that ask for tearing get it */
	struct policy_screen screens[POLICY_SCREENS];
	int nr_screens;
	struct {
		char app[96];
		enum policy_game mode;
	} games[POLICY_GAMES];
	int nr_games;
};

void policy_init(struct display_policy *policy);

/*
 * One line of firebox-display.conf; a line it doesn't know is skipped:
 *   rev=1766500000-1
 *   until=1766500020
 *   tearing=asked | off
 *   screen DP-1 hdr=on sdr=203 vrr=games | never | always
 *   game=fast | smooth <app id, to the end of the line>
 */
void policy_read_line(struct display_policy *policy, const char *line);

/* NULL when nothing was chosen for it: HDR off, variable refresh in games */
const struct policy_screen *policy_screen(const struct display_policy *policy, const char *name);
enum policy_game policy_game(const struct display_policy *policy, const char *app_id);

/* A game by its window: Steam's, a Windows program, gamescope, one that says so itself, or one you chose for */
bool policy_is_game(const struct display_policy *policy, const char *app_id, bool says_game);

bool policy_wants_vrr(const struct policy_screen *screen, bool game_full_screen);
bool policy_wants_tearing(const struct display_policy *policy, const char *app_id,
	bool full_screen, bool asked);

#endif /* FIREBOX_DISPLAY_POLICY_H */
