# The Chromebook fixes, for Hearth OS on Debian

The same two fixes Hearth from scratch has in Rust (`init/src/touch.rs`, `init/src/modules.rs`), as files Debian can use as they
are. Not used: Hearth OS on Debian does both in `os/system_files/usr/libexec/nimbus/hearth-machine-fit` (Dec 24, 2026). Both do nothing on a PC that isn't a Chromebook.

- `50-hearth-chromebook-sound.rules` → `/usr/lib/udev/rules.d/`: the sound processor's driver for a Chromebook whose maker isn't
  written as "Google" (HP's), before the plain sound driver takes the chip.
- `hearth-chromebook-touch` → `/usr/libexec/nimbus/`, run by `hearth-chromebook-touch.service` at start and by a link to it in
  `/usr/lib/systemd/system-sleep/` after a sleep.
- Debian's packages `alsa-ucm-conf` (Hearth's Debian build installs without "recommended" packages, and that's all it is to
  libasound2-data) and `firmware-sof-signed`.
- `conf.d/sof-glkrt5682ma` and what it includes, from `firmware.list`'s alsa-ucm-cros, for boards with Realtek headphones.

Not tried on a real PC yet.
