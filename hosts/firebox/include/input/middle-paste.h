/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FIREBOX_MIDDLE_PASTE_H
#define FIREBOX_MIDDLE_PASTE_H

#include <stdbool.h>

/** middle_paste_reload - read the setting (at the start and on --reconfigure) */
void middle_paste_reload(void);

/** middle_paste_on - selected text may be pasted with the middle button */
bool middle_paste_on(void);

#endif /* FIREBOX_MIDDLE_PASTE_H */
