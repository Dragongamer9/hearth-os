/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_TILING_H
#define FIREBOX_TILING_H

/** tiling_check - windows came, went, were minimized or the desktop changed: arrange them if that's on */
void tiling_check(void);

/** tiling_finish - stop the timer (on exit) */
void tiling_finish(void);

#endif /* FIREBOX_TILING_H */
