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
