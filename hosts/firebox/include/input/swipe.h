/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_SWIPE_H
#define FIREBOX_SWIPE_H

#include <stdbool.h>
#include <stdint.h>
#include "input/gesture-settings.h"

struct seat;

/*
 * Three- and four-finger swipes and pinches. Each function returns true when
 * Hearth keeps the event: the app under the pointer must not get it. An app
 * never sees the start of a gesture Hearth takes; one that turns out to be the
 * app's is sent to it whole, a few movements late.
 */

/** @natural: the desktops move with the fingers (the touchpad's natural scrolling) */
bool swipe_begin(struct seat *seat, uint32_t fingers, bool natural, uint32_t time_msec);
bool swipe_update(struct seat *seat, double dx, double dy, uint32_t time_msec);
bool swipe_end(struct seat *seat, bool cancelled, uint32_t time_msec);

bool pinch_begin(struct seat *seat, uint32_t fingers, uint32_t time_msec);
bool pinch_update(struct seat *seat, double dx, double dy, double scale,
	double rotation, uint32_t time_msec);
bool pinch_end(struct seat *seat, bool cancelled, uint32_t time_msec);

/**
 * swipe_touch - fingers on a touchscreen moved together
 * Starts the swipe for @fingers in @direction, already decided. False when
 * nothing of Hearth's is set for it, and the touch stays the app's.
 */
bool swipe_touch(struct seat *seat, uint32_t fingers,
	enum gesture_direction direction, uint32_t time_msec);

#endif /* FIREBOX_SWIPE_H */
