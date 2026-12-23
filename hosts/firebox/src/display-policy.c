// SPDX-License-Identifier: GPL-2.0-only
/* Firebox: what each screen and each full-screen game should do. See display-policy.h. */
#define _POSIX_C_SOURCE 200809L
#include "display-policy.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

void
policy_init(struct display_policy *policy)
{
	memset(policy, 0, sizeof(*policy));
	policy->tearing = true;
}

static void
read_screen(struct display_policy *policy, const char *rest)
{
	struct policy_screen screen = { .sdr = POLICY_SDR_NITS };
	int n = 0;
	if (sscanf(rest, " %63s%n", screen.name, &n) != 1) {
		return;
	}
	char word[48];
	for (rest += n; sscanf(rest, " %47s%n", word, &n) == 1; rest += n) {
		if (!strncmp(word, "hdr=", 4)) {
			screen.hdr = !strcmp(word + 4, "on");
		} else if (!strncmp(word, "sdr=", 4)) {
			int nits = atoi(word + 4);
			screen.sdr = nits <= 0 ? POLICY_SDR_NITS : nits < 80 ? 80 : nits > 500 ? 500 : nits;
		} else if (!strcmp(word, "vrr=never")) {
			screen.vrr = POLICY_VRR_NEVER;
		} else if (!strcmp(word, "vrr=always")) {
			screen.vrr = POLICY_VRR_ALWAYS;
		}
	}
	for (int i = 0; i < policy->nr_screens; i++) {
		if (!strcmp(policy->screens[i].name, screen.name)) {
			policy->screens[i] = screen;
			return;
		}
	}
	if (policy->nr_screens < POLICY_SCREENS) {
		policy->screens[policy->nr_screens++] = screen;
	}
}

static void
read_game(struct display_policy *policy, const char *rest)
{
	enum policy_game mode;
	if (!strncmp(rest, "fast ", 5)) {
		mode = POLICY_GAME_FAST;
		rest += 5;
	} else if (!strncmp(rest, "smooth ", 7)) {
		mode = POLICY_GAME_SMOOTH;
		rest += 7;
	} else {
		return;
	}
	size_t len = strcspn(rest, "\r\n");
	if (!len || len >= sizeof(policy->games[0].app) || policy->nr_games >= POLICY_GAMES) {
		return;
	}
	memcpy(policy->games[policy->nr_games].app, rest, len);
	policy->games[policy->nr_games].app[len] = '\0';
	policy->games[policy->nr_games++].mode = mode;
}

void
policy_read_line(struct display_policy *policy, const char *line)
{
	line += strspn(line, " \t");
	if (!strncmp(line, "screen ", 7)) {
		read_screen(policy, line + 7);
	} else if (!strncmp(line, "game=", 5)) {
		read_game(policy, line + 5);
	} else if (!strncmp(line, "tearing=", 8)) {
		policy->tearing = strncmp(line + 8, "off", 3) != 0;
	} else if (!strncmp(line, "until=", 6)) {
		policy->until = atol(line + 6);
	} else if (!strncmp(line, "rev=", 4)) {
		sscanf(line + 4, "%47[0-9A-Za-z.-]", policy->rev);
	}
}

const struct policy_screen *
policy_screen(const struct display_policy *policy, const char *name)
{
	for (int i = 0; name && i < policy->nr_screens; i++) {
		if (!strcmp(policy->screens[i].name, name)) {
			return &policy->screens[i];
		}
	}
	return NULL;
}

enum policy_game
policy_game(const struct display_policy *policy, const char *app_id)
{
	for (int i = 0; app_id && i < policy->nr_games; i++) {
		if (!strcmp(policy->games[i].app, app_id)) {
			return policy->games[i].mode;
		}
	}
	return POLICY_GAME_AUTO;
}

bool
policy_is_game(const struct display_policy *policy, const char *app_id, bool says_game)
{
	if (says_game) {
		return true;
	}
	if (!app_id || !*app_id) {
		return false;
	}
	size_t len = strlen(app_id);
	return !strncmp(app_id, "steam_app_", 10)
		|| (len > 4 && !strcasecmp(app_id + len - 4, ".exe"))
		|| !strncasecmp(app_id, "gamescope", 9)
		|| policy_game(policy, app_id) != POLICY_GAME_AUTO;
}

bool
policy_wants_vrr(const struct policy_screen *screen, bool game_full_screen)
{
	switch (screen ? screen->vrr : POLICY_VRR_GAMES) {
	case POLICY_VRR_NEVER:
		return false;
	case POLICY_VRR_ALWAYS:
		return true;
	case POLICY_VRR_GAMES:
		break;
	}
	return game_full_screen;
}

bool
policy_wants_tearing(const struct display_policy *policy, const char *app_id,
		bool full_screen, bool asked)
{
	if (!full_screen) {
		return false;
	}
	switch (policy_game(policy, app_id)) {
	case POLICY_GAME_FAST:
		return true;
	case POLICY_GAME_SMOOTH:
		return false;
	case POLICY_GAME_AUTO:
		break;
	}
	return policy->tearing && asked;
}
