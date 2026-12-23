/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_GESTURE_TEST_H
#define FIREBOX_GESTURE_TEST_H

#include <stdbool.h>

/*
 * For the tests only: a pretend touchpad and touchscreen, moved by lines
 * written to the pipe FIREBOX_GESTURE_TEST names. Without it nothing here does
 * anything.
 */
void gesture_test_init(void);
void gesture_test_finish(void);

/** gesture_test_natural - the pretend touchpad's natural scrolling (off) */
bool gesture_test_natural(void);

#endif /* FIREBOX_GESTURE_TEST_H */
