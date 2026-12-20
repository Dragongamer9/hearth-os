# Firebox in the Hearth OS image (plan for the next image)

The owner, Dec 18, 2026: "firebox needs to replace Labwc", "all firebox is is just labwc". Firebox (`hosts/firebox`,
labwc 0.20.3 with SceneFX) is THE compositor Mantel runs on. Today it reaches PCs only with the Hearth Store's Session
part, which the login screen uses only once sign-in is set up (Store › Session › Set up sign-in). The next Hearth OS
image should carry it itself, so every PC starts Firebox from its first sign-in. **Nothing here is built or shipped
yet**: this is the list of changes for that image, waiting for the owner's word and version number (red flags 1, 5, 14).

## What's already ready on bughunt (ships as Store updates now)

- `nimbus-session` looks for Firebox next to itself (the Store's Session part), then `/usr/bin/firebox` (the next
  image), then `/usr/libexec/hearth/firebox`. No image change is needed for the session to find it.
- The safe start (red flag 2), in steps: Firebox with its effects → Firebox in safe mode (`FIREBOX_SAFE=1`: no blur,
  shadows or rounded corners; Mantel's glass is the wallpaper style) → stock labwc, the hidden last resort, only when
  Firebox is missing, SceneFX can't run at all (`firebox --check-gpu` says no), or Firebox didn't start even in safe
  mode. Each step down is told once, with Try Firebox again. `hosts/linux/test/test_firebox_session.py`.
- Desktop Mode's `rc.xml` has no form Firebox calls deprecated, and `firebox.yml › config-check` starts Firebox (full and
  safe mode) and the image's stock labwc headless with the exact generated `rc.xml` and fails on any config error.

## Changes for the next image

1. **Build Firebox in the builder stage** (`os-bases/peppermint/Containerfile` and `builder.sh`):
   - `Containerfile`, builder stage: `COPY hosts/firebox /src-firebox` (next to `COPY hosts/firehold-comp ...`).
   - `builder.sh`: the same meson setup and build as `.github/scripts/firebox-build.sh` (its own wayland,
     wayland-protocols, pixman, xkbcommon, wlroots 0.20 and SceneFX 0.5 linked in statically; trixie's are too old),
     installed as `/output/usr/bin/firebox` (stripped), with `hosts/firebox/LICENSE` as
     `/output/usr/share/doc/firebox/copyright` and a `SOURCE.txt` naming the commit (GPL-2.0: the source goes with it).
     Its runtime libraries (libinput, libseat, libdrm, libgbm, EGL/GLES, cairo, pango, librsvg, libxml2, xcb) go into
     `builder-runtime-deps.txt` like the other built programs'.
   - The build adds about 6 minutes to the image build (the Session part's Firebox build takes that long in CI).
2. **The image's session starts it**: nothing to change: the image's `/usr/bin/nimbus-session` is this repository's
   `hosts/linux/session/nimbus-session`, which already finds `/usr/bin/firebox`.
3. **Store parts stay ahead of the image**: the Session part keeps carrying its own Firebox (newer fixes reach PCs
   without an image), found first; the image's `/usr/bin/firebox` is the built-in copy it falls back to (red flag 14).
4. **Image checks** (`base-peppermint.yml`'s image check): `/usr/bin/firebox --version` runs, `firebox --check-gpu`
   answers (with Mesa's software drawing it says ok or why not; it must not crash), and `/usr/bin/labwc` is there.
5. **Tests to change with it**: `test_firebox_session.py › FireboxShips` asserts Firebox isn't in `build.sh` today
   (the Store-only rule); the image change replaces that with "the image builds Firebox into /usr/bin/firebox".
6. **Recovery USB** (`os/recovery`): keeps stock labwc (it must start on any graphics, with no Store and no SceneFX).

## Is a minimal emergency labwc still needed? Yes, for now

Keep Debian's `labwc` package (about 1 MB, from trixie-backports) as the hidden last resort:

- Firebox's scene draws only with SceneFX's GLES2 renderer, so on graphics where that renderer can't be created at all
  (`firebox --check-gpu` says no: no GLES2 driver, a broken Mesa, some virtual machines) even Firebox's safe mode can't
  draw. Stock labwc can use the pixman (CPU) or Vulkan renderer there, so the PC still reaches a desktop (red flag 2).
- A broken Firebox from a Store Session update, or a build bug in the image's own copy, must never leave a black screen.

It's never shown as a choice: the person only ever sees "Firebox", "Firebox in safe mode" or "Desktop Mode is on its
emergency fallback" with the reason and Try Firebox again. It can go once Firebox's safe mode can draw without SceneFX
(a pixman path in `hosts/firebox`) and that has been proven on the owner's devices.
