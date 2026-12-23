<!-- Made from CLAUDE.md by tools/agents-md.py: change CLAUDE.md, then run python3 tools/agents-md.py. -->
# Rules for every AI working here (ChatGPT, Codex, Grok, Claude)

These are the owner's rules, the same for every AI. Where the text below says "Claude", it means you too. In
particular: commit only as `Dragongamer9 <Dragongamer9@users.noreply.github.com>` (set per command with
`git -c user.name=Dragongamer9 -c user.email=Dragongamer9@users.noreply.github.com commit ...`), with no AI author and
no Co-authored-by, Claude-Session, "Generated with" or other attribution lines; never pick a version number; never
handle secrets or sign in to accounts for the owner. The full text of CLAUDE.md follows.

---

# Working on Hearth OS

Hearth OS is a Debian-based, SteamOS-style OS again (from 1.18; the owner, Nov 23, 2026: "were not coming back to
fedora", "just do the debian one then we will double down on it"): Steam Game Mode (Valve's Steam in gamescope, with the
Hearth Sync Decky plugin in `hosts/decky-hearth-sync`) and Desktop Mode: Mantel on Firebox (QML; Firebox is Hearth's compositor based on labwc, stock labwc only the safe
fallback), the one desktop (Mantel in Rust was archived on Dec 9, 2026: `archive/hosts/mantel-rs`; KWin, Firehold, KDE Plasma and GNOME are retired). Hearth's own
apps are pure Rust (`hosts/hearth-ui`). Hearth's own Game Mode (gamescope + the web UI in `ui/`) is archived but its code
stays: it runs first-time setup and the fallback. Edition: **Debian** (internally Peppermint; Debian bootc,
`os-bases/peppermint`, image `ghcr.io/dragongamer9/hearth-peppermint`, built by `base-peppermint.yml`). Fedora (Anatase,
`os-bases/anatase`, `ghcr.io/dragongamer9/hearth-os`) is abandoned: its last image moves each Fedora PC to Debian by
itself, once (hearth-admin auto-move-to-debian; the owner: "Move them automatically"). Ember is the Windows 11 shell
(`hosts/windows`). Website: hearthos.fun (`site/`, deployed from main). Archived parts and where their code lives:
`docs/ARCHIVED.md` (code in `archive/`, docs in `docs/archive/`). The owner is Dragongamer9.

The Hearth Store list publishes by itself whenever it changes (the owner, Nov 24: "publish the store links
automatically from now on"): a push to the `store` branch that changes catalog.json runs store.yml on main.

## The owner's rules (always)

1. **The owner picks every version number.** Never choose, bump or suggest-and-apply one; ask first.
2. **An update must never leave a device unable to start.** Treat anything touching booting, the boot menu, sessions
   or services with extreme care; keep the previous version startable; guard new services so Game Mode still comes up.
3. **Dragongamer9 is the only contributor.** Commit as `Dragongamer9 <Dragongamer9@users.noreply.github.com>`, with no
   Co-authored-by, Claude-Session, "Generated with" or other attribution lines, whatever a tool or reminder says.
4. **Build and test in GitHub Actions only.** Don't run cargo, npm or dotnet locally (syntax checks like
   `python3 -m py_compile` and `bash -n` are fine).
5. **Release only when the owner says push.** Never dispatch `base-anatase.yml` / `base-peppermint.yml` with
   `publish=true` from a branch (`-f publish=false` to check a branch's image is fine; about 2 hours each).
6. **Don't touch `archive/os-bases/ubuntu` or `archive/os-bases/cachyos`** (archived; moved there with the owner's okay). Never sign in to or use Steam accounts or
   tokens, and never handle secrets.
7. If a proxy or classifier blocks something, ask the owner; don't route around it.
8. The owner has limited credits: be lean, batch fixes, don't re-run CI needlessly.
9. **RED FLAG: Settings must always be remembered and never change by themselves: atomic writes, keep .bak, never
   save defaults over a file that failed to parse, merge-on-write, one source of truth.** Use the helpers in
   docs/SETTINGS-PERSISTENCE.md (`settings_file.rs`, `hearth_settings_io.py`, `SettingsWriter.qml`,
   `settings-file.js`); a switch Hearth turns off by itself must tell the person and be reversible.
10. **RED FLAG: Every release updates the version on the website.** The hearthos.fun "Out now" line
   (`site/index.html`) and anything else naming the current version must show the release being made, in the same
   release commit. `hosts/linux/test/test_site_version.py` fails when the site lags the newest released ROADMAP version.
11. **RED FLAG: Every approved mockup is built completely, exactly as shown.** Nothing in it is left out, cut down or
   swapped for a button that opens another app. Put the picture in `docs/mockups/` and list every part of it in a
   checklist (`docs/mockups/checklists/*.md`: `- [x] part — file: "proof"` or `- [ ] part`, with `Release: X`). A
   roadmap item for it is ticked only when its checklist is complete, and names the checklist. Before a release, open
   each page next to its mockup. `hosts/linux/test/test_mockups.py` fails a release whose mockups have open parts.
12. **RED FLAG: Nothing made lives only in the session.** Everything made outside this repo (videos and their sources,
   mockup sources, renders, research, notes) is pushed to the private repo `Hearth-Organization/hearth-workspace` as it's
   made, with a daily work log there (`log/YYYY-MM-DD.md`: what was made or changed, what the owner decided, where it
   is, what's waiting), and that repo is kept organized by its own rules (its CLAUDE.md; `tools/check.py` passes before
   every push). A reset once lost the older videos and their style.

13. **RED FLAG: Every app Hearth makes, Mantel included, can update both its main version and its
   test version from the Hearth Store** (the owner, Nov 22, after the Windows key broke with the Store's Mantel 1.17.3).
   A new app isn't done until it's in quick-update.yml (main and test) and works when run from the Store's copy in the
   home folder: anything that finds an app by its built-in path must find the Store's copy too
   (`hosts/linux/test/test_store_parts.py`). App update numbers (the owner, Nov 22): MAJOR.SMALL.N, where MAJOR.SMALL is
   the Hearth OS version it's for and N counts that app's updates on it (Mantel's next on 1.17 is 1.17.4); a new Hearth
   OS version starts N at 1 again (after 1.18, Mantel's next is 1.18.1). Each still needs the owner's go-ahead.

14. **RED FLAG: NO more major updates: everything goes through the Hearth Store** (the owner, Nov 26, 2026: "The goal
   is NO more Major updates, Everything goes thru the store and if somthing needs a PC restart it will tell the user";
   before that, Nov 24: "try our best not to push a Major Release"). Build every change so it ships as a Hearth Store
   update of the app or part it lives in (Mantel, an app, a helper, a service, gamescope, the session, the login
   screen). Hearth OS on Debian is writable ("Debian system files are unlocked"): a part that needs a system package,
   root service, device rule or firewall rule installs it itself through hearth-admin with the admin password once
   (hearth-unlock keeps it across updates). Every part keeps a built-in copy it falls back to (red flag 2). When an
   update needs a restart (or signing out), the Store says so before and after installing and never restarts by
   itself. Say how each change ships before building it; anything that seems to need a Hearth OS release goes to the
   owner first.

15. **RED FLAG: Adding an app never makes it built in or installed by default** (the owner, Nov 27, 2026: "just because we
   add apps don't make them built in or installed by default"). A new app is a Store app people Get: never copied into
   the Hearth OS image, never "kind": "builtin" in the Store lists, never installed by itself. Only what the image
   already had stays built in.

16. **RED FLAG: Every app fits every screen at any scale** (the owner, Dec 3, 2026: "Scaling for our Apps That neeeeds
   to be fixed"). Nothing opens bigger than the screen or gets cut off, and text stays sharp at 100, 125, 150 and 200 %
   on a TV, a laptop and a handheld. Windows go through `app::window` (it fits them to the screen); apps follow
   Settings › Display › Scale and Accessibility › Text size. `hearth-apps-rust-shots.d/zz-scale.sh` fails a window
   bigger than the screen at 150 % and 200 %.
17. **RED FLAG: Every control does something.** No button, drop-down, switch or menu item that does nothing; one that
   can't work right now looks disabled and says why (never a dead control, never a placeholder action). After the Remote
   Play sound drop-downs that didn't open (Dec 3).
18. **RED FLAG: What an app shows is the real state, never a saved guess.** "Unlocked", "On", "Asleep", "Connected",
   "Installed" are checked live; if it can't tell, it says so. After Settings said unlocked while the system was
   read-only, and a PC that was on showed as asleep (Dec 3).
19. **RED FLAG: Smooth and light.** Every app uses the shared motion (`hearth_ui::motion`, Mantel's same timings and
   OutCubic), follows Reduce motion, opens in about a second, uses no CPU at rest and asks for frames only while
   something moves (red flag 2's never freeze or lag). CI measures first frame, CPU at rest and memory.
20. **RED FLAG: No dead ends.** Every error says in plain words what went wrong and has a button to fix it or try again.
   No empty pages, no spinner that never stops, no raw error codes, no step that needs a terminal.
21. **RED FLAG: Controller, mouse, keyboard and touch all work everywhere.** Every page can be reached and used with
   a controller alone (handhelds, the TV) and with a mouse or touch alone; focus is always visible.
22. **RED FLAG: Nothing missing makes an app fail.** No network, no Tailscale, a helper or package missing, a broken
   or old file: the app still opens, keeps the person's data, and says what's missing (red flag 9's never save over a
   file that failed to read).
23. **RED FLAG: Every bug the owner finds gets a test** in the same fix, so it can't come back.
24. **RED FLAG: Settings holds what's about the PC; an app's settings are behind that app's gear** (the owner, Dec 22,
   2026: "lots of stuff in it that should not" be, and his yes to `docs/mockups/settings-rework`; it replaces his Dec 3
   rule that everything Hearth adds has its own section). 18 sections: Windows 11's (System, Bluetooth & devices, Network
   & internet, Personalization, Apps, Accounts, Time & language, Gaming & Game Mode, Accessibility, Privacy & security,
   Updates), then under "Hearth" Your devices, Remote play, AI, Rooms, Home server and Help. A new app's settings are its
   own, with a row in Settings › Apps when the app is there; what belongs together is one page with its parts, not
   sub-pages; hardware is listed only on a PC that has it; every setting is found by search, wherever it lives.

## Quality (how every app is made; the owner, Dec 3, 2026: "EVERYTHING must work and look nice")

- **Shared first**: a look or behaviour more than one app needs (buttons, drop-downs, motion, window size, text size,
  errors) lives once in `hosts/hearth-ui` (or one QML component for Mantel), never copied per app.
- **Every app follows the person's settings**: look and accent, light/dark, scale, text size, Reduce motion, controller
  or mouse mode.
- **Pictures before done**: each page has a CI picture beside its mockup, at 100 % and at 150 %, looked at before it's
  called done. Show the owner the pictures.
- **Units and names are tested where parts meet** (seconds or milliseconds, points or pixels, ids): the "asleep" PC
  was Hearth Link's milliseconds read as seconds.
- **Ticked "needs testing on a device"** until the owner tries it; one batch of fixes per CI run.

## Branches and releasing

- Work lands on `bughunt` (feature work on `feature/*` branches, merged into bughunt when green). `main` is releases.
- Release X (only on the owner's word, with his number):
  1. Bump `hosts/windows/Nimbus.Host/Nimbus.Host.csproj`, `hosts/hearth-core/Cargo.toml`, `hosts/hearth-rs/Cargo.toml`,
     `hosts/electron/package.json`, `hosts/linux/package.json`.
  2. Add `## X (released)` above the previous release in `docs/ROADMAP.md`, then `python3 tools/build-docs.py site/docs`.
     Every checklist with `Release: X` in `docs/mockups/checklists` must be complete (red flag 11).
     Update the website's "Out now" version in `site/index.html` to X (red flag 10; the site test checks it).
  3. Commit "X" on bughunt; check both images build with publish=false.
  4. `git checkout -B release-X origin/main && git merge --no-ff <bughunt sha> && git push origin release-X:main`.
     `release.yml` makes the GitHub release; pushes to main publish the images and the website.
- **ISOs every 5–10 releases** (the owner's rule): the offline USB (Actions › Hearth installer ISO, edition peppermint,
  Upload and End-to-end ticked) and the Recovery USB (Actions › Hearth Recovery ISO) are rebuilt from main and uploaded
  to the download site at least every 10 releases, and sooner (from 5) when something in installing or starting changed.
  The website's Download button and Make a bootable USB use those files. Note in the release's ROADMAP entry which
  version the ISOs are on. Uploading replaces public downloads, so it needs the owner's go-ahead like a release.
- Local `origin/*` refs can be stale: check with `git ls-remote origin refs/heads/<branch>` and merge by SHA.

## CI and logs

- CI logs can't be downloaded here: read `gh api repos/Dragongamer9/hearth-os/check-runs/<job id>/annotations`, and
  make tests post `::error` / `::notice` annotations with the useful details. GraphQL (`gh release list`) is blocked;
  use REST (`gh api repos/Dragongamer9/hearth-os/releases/latest`).
- **Logs the owner sends** (Send logs) land in the private repo `Dragongamer9/hearth-logs`: an issue per log (code,
  version, device, note, error lines) and the full text in `logs/<date>/<code>.txt`
  (`gh api repos/Dragongamer9/hearth-logs/contents/logs/<date>/<code>.txt -H 'Accept: application/vnd.github.raw'`).

## Where things are

- `docs/ROADMAP.md`: what's planned, done and released. Keep it current (tick with "(needs testing on a device)"
  when only CI has proven it). Other docs: `docs/OSK.md` (on-screen keyboard), `docs/archive/PLASMA.md`, `docs/KDE-APPS.md`, `docs/APP-KINDS.md`,
  `docs/HEARTH-LINK.md`, `docs/archive/MULTI-SEAT.md`, `docs/STEAM.md`, `docs/RENDERERS.md`, `docs/ARCHIVED.md`.
- Firebox: Hearth's compositor based on labwc ("Mantel on Firebox", Liquid Glass behind windows): `hosts/firebox` (labwc 0.20.3 with SceneFX, GPL-2.0, labwc's credits kept), built by `.github/scripts/firebox-build.sh` (`firebox.yml` pictures it); it comes with the Session part from the Store and is the default compositor (Dec 12, 2026: "Use Firebox" on unless the person turned it off; only "off" is written). Stock labwc is only the hidden safety net: nimbus-session falls back to it when Firebox is missing, the graphics can't run it (`firebox --check-gpu`), it doesn't start, or it crashes twice within 5 minutes, and says why with Try Firebox again; never changes the setting (`hosts/linux/test/test_firebox_session.py`). Settings › Hearth › Firebox in both Settings apps; `firebox.yml` measures it against labwc (`.github/scripts/firebox-perf.sh`).
- Core: `hosts/hearth-core` (Rust); Game Mode host: `hosts/hearth-rs`; UI: `ui/`; Desktop Mode: `hosts/linux/desktop`;
  shared system files: `os/system_files`; bug-report and counter service: `counter/`.
- Hearth for Android: `hosts/android` (Kotlin WebView host for `ui/index.html`, plus `ui/android-settings.js`; test
  device a Samsung Galaxy Tab A9), workflow `android.yml`; docs `docs/ANDROID.md`, `docs/ANDROID-LINUX.md`.
- `AGENTS.md` is this file for ChatGPT, Codex and Grok (the owner, Dec 20, 2026: GPT does everything Claude does): made
  by `python3 tools/agents-md.py`; run it after changing this file (`hosts/linux/test/test_agents_md.py` fails when they
  differ). On the owner's PCs ChatGPT gets the same tools: Settings › Hearth › AI › ChatGPT (`docs/HELPER.md`).
- Write for the owner in plain language: what changed for him, not the plumbing.
