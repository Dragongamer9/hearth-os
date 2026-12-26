# Hearth's gamescope: the cooler's screen in Steam's Game Mode

The owner approved it on Dec 18, 2026 (Hearth Cooler Screen, board 4: Game Mode's games on the cooler's screen).

**The problem.** Steam's Game Mode is gamescope, and gamescope drives one screen: when it sets up the main screen it
turns every other screen of the graphics card off. The owner's Corsair Nautilus II LCD is one of those screens (DP-3,
EDID "Nautilus LCD", 640 x 480), so it went dark in Game Mode. Only the program in charge of the graphics card (the DRM
master, gamescope) can turn a screen on, so nothing outside gamescope can draw on it by itself.

**How it works.** The kernel lets the master hand one screen to another program: a DRM lease (what VR headsets use).

1. `hearth_lease.h` + `gamescope-hearth-lease.patch`: Debian's own gamescope (trixie-backports, what Hearth OS
   installs), with one addition. When the session sets `HEARTH_GAMESCOPE_LEASE=DP-3`, gamescope leases that connector,
   the display engine (CRTC) driving it (or a free one) and that engine's own primary plane, *before* it sets up the
   main screen, and leaves those out of everything it does afterwards (its commits never touch them, libliftoff can't
   use the plane). Then it starts `HEARTH_GAMESCOPE_LEASE_CMD` with the lease as fd 3. Anything that doesn't fit (not
   connected, one CRTC only, a plane shared with other CRTCs, the lease refused, the helper missing) leases nothing and
   gamescope runs exactly as Debian's.
2. `hearth-cooler-kms.c`: the helper. It turns the cooler's screen on and shows the pictures Hearth Cooler Screen writes
   in Game Mode (`$XDG_RUNTIME_DIR/hearth/cooler-frame`, 640 x 480 B,G,R,X). It sleeps in `poll()` on inotify until a
   new picture comes (no CPU at rest), takes no input and no focus (no input device, no window), and ends with
   gamescope (SIGTERM from gamescope's exit and `PR_SET_PDEATHSIG`; the lease ends when gamescope does). It writes
   `cooler-frame.taken` so the app can say the screen is showing.
3. The session (`hosts/linux/session/nimbus-session`, its `cooler in game mode` block) uses Hearth's gamescope only when
   Hearth Cooler Screen is on, "Show the cooler screen in Game Mode" isn't off, a cooler's screen is connected, all three
   programs are there and `gamescope --version` runs. Otherwise Steam Game Mode starts exactly as before.

4. `gamescope-no-surface.patch`: gamescope stopped ("Assertion `surface' failed" in wlroots) when it gave the keyboard or
   the pointer to a window that had just gone, and Game Mode fell over (Dec 24, 2026). With the patch it goes on. A PC
   keeps the system's gamescope until that very crash happens there (`~/.local/state/hearth/gamescope-no-surface`); from
   then on it uses Hearth's, with or without a cooler's screen, by the same guard as below.

**Red flag 2 (Game Mode always comes up).** If Hearth's gamescope ends with an error within 20 seconds, the session marks
that copy failed (`~/.local/state/hearth/cooler-gamescope-failed`) and starts Steam Game Mode again at once with the
system's gamescope; a crash later (abort, fault) is marked too. A marked copy is never used again; Hearth Cooler Screen
says why, with Try again (which removes the mark). A newer Session part (another folder) is tried on its own. A helper
that crashes or is missing never affects gamescope (it's a separate process; a missing one means nothing is leased).
Nothing here writes a setting.

**How it ships.** With the Session part from the Hearth Store (quick-update.yml, `hearth-session`): `gamescope/` next to
`nimbus-session` holds `gamescope`, `gamescopereaper`, `hearth-cooler-kms`, the license and `SOURCE.txt`. Built in
Debian trixie by `.github/scripts/gamescope-hearth-build.sh` (Debian's source package and build, plus the patch). If it
doesn't build, the session ships without it. The image's gamescope is never changed; the image's built-in session has
no `gamescope/` beside it, so only the Store's session can use it.

**Tests.** `.github/workflows/gamescope-hearth.yml`: the CRTC and plane choice (unit tests), a stand-in gamescope on a
virtual graphics card (vkms) leasing the screen with the same code and starting the helper, the board's game face shown,
no CPU at rest, a crashing or missing helper leaving it running, the helper ending with it, a picture of what's on the
screen; Debian's gamescope built with the patch and run headless next to Debian's own; the session's guard
(`hosts/linux/test/test_cooler_gamemode.py`). What CI can't do: a real NVIDIA card with gamescope's own DRM backend.
That needs the owner's PC (needs testing on a device).

gamescope is BSD-2-Clause (Valve and the gamescope authors); its license goes with the part.
