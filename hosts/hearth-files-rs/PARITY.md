# hearth-files in Rust: what's ported

The Python hearth-files (`hosts/linux/desktop/shell/hearth-files`, with `hearth_files_extras.py`, about 5,700 lines
and 85 commands) in Rust, command for command: the same arguments, the same JSON. First for Hearth from scratch,
which has no Python; later it can replace the Python one on the Debian edition too (through the Store, after the
owner says). `tests/parity.py` runs both on the same folders and compares every answer (`hearth-files-rs.yml`).

`[x]` ported and compared, `[~]` ported with a known difference, `[ ]` not yet.

## Stage 1: opening Files, This PC, everyday changes
- [x] list PATH [--hidden] (tags from user.xdg.tags; the Trash's original places) — not yet: Briefcase looks
- [~] places — your folders, Screenshots, Saved Games, Games, Steam libraries, bookmarks, drives, Trash. Not yet:
  accounts, Briefcases, Hearth Storage and your devices' places
- [~] this-pc — Folders, Hearth (C:) and every mounted drive with its letter. Not yet: plugged-in drives that aren't
  mounted, CD/DVD drives with no disc, network locations
- [x] letter-set KEY LETTER (D: to Y:, the same file and rules as hearth_drive_letters.py)
- [x] cdrive
- [x] mkdir, new-file, rename
- [x] trash (the freedesktop Trash; drives' own .Trash-UID), restore, untrash, empty-trash, delete
- [x] recent (recently-used.xbel) — not yet: Settings › Privacy's recent-files choices, activities
- [x] bookmarks, bookmark-add, bookmark-remove
- [x] prefs, prefs-set (merged under the lock, .bak kept: settings_file.rs)

## Stage 2: copying and the details
- [x] copy, move (with --decide / --default, progress lines, stopping cleanly), conflicts, link
- [x] watch (inotify: a folder's changes as they happen) — not yet: network folders (polled), watch --mounts
- [ ] info, props, count, checksum, chmod, peek
- [ ] search
- [ ] installed-apps, app-sizes

## Stage 3: opening things
- [ ] apps, open, set-default, open-plan, run, make-runnable, open-text, desktop-launch, open-choice, terminal
- [ ] appimage-info, appimage-run, appimage-menu-add, appimage-menu-remove
- [ ] templates, from-template, batch-rename
- [ ] compress, extract
- [ ] clip-set, clip-get, thumbs
- [ ] eject, mount, unmount

## Stage 4: the extras and the network
- [ ] tags, tag-set, tag-list, tag-find, git-status, iso-mount, iso-unmount, portable, portable-mount, portable-unmount,
  service-menus, service-run, sharing, share, recent-prefs, recent-prefs-set, recent-forget, activity-mark,
  activity-tidy, chmod-tree, groups, chgrp, tv-list, tv-send
- [ ] account-open, net-open, net-auto, net-autoconnect, net-wake, devices-refresh, hearth:// (Hearth Storage)
