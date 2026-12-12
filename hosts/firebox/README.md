# Firebox

Hearth's own Wayland compositor for Desktop Mode ("Mantel on Firebox"), named by the owner on Dec 12, 2026.

**Firebox is based on [labwc](https://github.com/labwc/labwc)** (copyright the labwc authors; GPL-2.0-only). It tracks
the labwc release Hearth OS installs, with Hearth's patches on top, and its full source lives here, in the public
hearth-os repository, under labwc's license (that is also Hearth's GPL source offer for it). labwc's copyright notices,
credits and license stay intact in every file.

What Firebox adds (the owner, Dec 12: "since we can make labwc our own thing, we can make our own code for it and make
it do whatever we want and it still be light"):

- Liquid Glass behind surfaces: the standard `ext-background-effect-v1` protocol (blur behind a window, a panel or a
  pop-up, for Mantel, Hearth's apps and any app that asks), and a Hearth extension for the rest of the glass (lensing at
  the rim, the specular rim). Drawn through SceneFX (the wlroots scene graph with effects, from the SwayFX project):
  a downscaled dual-Kawase blur, redrawn only where something changed, nothing at rest.
- An off switch, and no effect at all where the graphics card or renderer can't do it (Firebox keeps running).

Safety (red flag 2): stock labwc stays installed. If Firebox fails to start, or stops twice right after you sign in,
the session starts labwc instead and tells you. Firebox ships as a Hearth Store update of the session part, only once
it's tested.

## Status

Planning (Dec 12). What Debian gives (firebox.yml, run 48972724653):

- Hearth OS (trixie) installs labwc 0.8.3 on wlroots 0.18 (trixie-backports has no labwc).
- SceneFX is only in Debian unstable: 0.5 (libscenefx-0.5), built for wlroots 0.20 (unstable has wlroots 0.19 and 0.20).
- So Firebox builds its own wlroots 0.20 and SceneFX 0.5 inside its own build (meson subprojects, linked into the
  one firebox binary), on labwc's release for wlroots 0.20, instead of using trixie's wlroots 0.18. Nothing on the
  system changes; stock labwc 0.8.3 stays as the fallback.

Step 2 (Dec 12): labwc 0.20.3 (the release for wlroots 0.20) is in this folder as released (its own commit), with
Firebox's changes on top:

- SceneFX's scene and renderer in place of wlroots' (`#include <scenefx/types/wlr_scene.h>`, `fx_renderer_create`).
- `src/background-effect.c`: ext-background-effect-v1. A surface that asks gets a blur just below it, one per shape in the
  region it asks for, each with that shape's own rounded corners (read from the region). Strength 0-100 from `firebox.conf` in labwc's config folder
  (`blur=25`, Mantel writes Hearth's own in ~/.config/hearth) or `FIREBOX_BLUR`; 0 turns it off. `firebox --reconfigure` (the same as labwc's) applies a change live.
- The program is `firebox`; it reads labwc's own config folders and files, so Mantel's labwc setup works unchanged.
- `subprojects/`: wayland 1.24, wayland-protocols 1.47, pixman 0.46, xkbcommon, wlroots 0.20 and SceneFX 0.5, built into the one program
  (trixie has older ones). Their sources are pinned there (all MIT); the Session part that carries Firebox has its
  license and a note of exactly which source it was built from (firebox-LICENSE, firebox-SOURCE.txt).
- `hearth/blur-demo`: the picture test (firebox.yml): an app window with a glass panel over it.

First working build (Dec 12, firebox.yml run 48979335373): Firebox builds on trixie (3.9 MB, labwc 0.20.3 on wlroots
0.20.2 with SceneFX 0.5) and runs on Hearth OS's own image (Mesa's software OpenGL on the runner's virtual screen).
Its picture shows an app window behind a glass panel, blurred inside the panel's rounded shape (blur 70), and sharp
with blur 0 (ci/firebox-shots). Not shipped: the next steps are the session part (start Firebox, stock labwc as the
automatic fallback), a test on a real PC, then the Store.

How it ships (Dec 12): with the Hearth Store's Session part (quick-update.yml hearth-session builds it with
`.github/scripts/firebox-build.sh` and puts it next to nimbus-session). Nothing in the Hearth OS image, never an app of
its own. It runs only with "Use Firebox (Liquid Glass behind windows)" on (Settings › Personalization › Glass, off by
default; session.conf HEARTH_FIREBOX). nimbus-session's safe start: missing, ending right away, Mantel not up in 45 s or
a crash → stock labwc for that sign-in, said once; twice in a row → labwc until it's turned on again
(hosts/linux/test/test_firebox_session.py, with a broken Firebox). Needs testing on a device.

