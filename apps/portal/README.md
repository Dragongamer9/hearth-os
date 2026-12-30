# Lumen file chooser portal

Lumen implements native `OpenFile` with browsing, a location field, scrolling,
single/multiple file or directory selection, hidden files, thumbnail previews,
glob filters and MIME filters. Each request has its own child process and pipe.
Escape/window close cancels immediately; frontend `Request.Close` kills and reaps
that request's picker. Filenames remain raw Unix bytes through IPC and become
percent-encoded `file://` URIs at the portal boundary.

`SaveFile`, `SaveFiles`, and open requests containing application-specific
`choices` are delegated to **xdg-desktop-portal-gtk**. Lumen forwards the original
options and results and bridges `Request.Close` to GTK's request object. This
requires the GTK backend to be installed. The chooser never creates or overwrites
the selected destination itself. Saving uses GTK UI, not the native picker.

## Installation and session startup

The [installer](../../tools/install.sh) supports `--portal-only --no-build` to
install just the two existing release binaries and their registration files.
It honors `XDG_DATA_HOME` and `XDG_CONFIG_HOME`, writes the user D-Bus activation
service and `lumen.portal`, and selects it only in `lumen-portals.conf`. It does
not overwrite other desktops' config. Only the exact global override generated
by the old Lumen installer is removed during migration.

The installed xdg-desktop-portal 1.22.1 was verified to discover this user data
path without `XDG_DESKTOP_PORTAL_DIR`. Older portal frontend versions were not
tested. Backend activation locates the picker beside its executable rather than
relying on D-Bus's PATH.

[Session startup](../../src/session.rs) exports the installed application PATH,
Wayland socket, desktop and XDG paths before invoking `lumen-portal
--start-frontend`. The helper first requests normal D-Bus activation. If that
fails (including an inactive `graphical-session.target` Requisite), it execs the
frontend directly, without `--replace`. `setpriv --pdeathsig TERM` ties this
direct fallback to Lumen's lifetime. It does not start/stop the shared graphical
target or replace another session's active portal.

Installing binaries does **not** refresh already running daemons. Verify the
backend bus owner's executable and outstanding requests before refreshing an old
backend. A backend-only refresh suffices when the frontend already routes to
Lumen; do not restart other portals or the compositor without separate evidence.
The backend now holds a connection to its original Wayland display and releases
its bus name when that display disconnects, including after D-Bus activation.
It never replaces another live backend. No host daemon refresh is performed by
the installer or tests.

## Verification

```sh
cargo test -p lumen-portal -p lumen-picker
cargo build -p lumen-portal -p lumen-picker
python3 apps/portal/tests/integration.py
LUMEN_TEST_DIRECT_START=1 python3 apps/portal/tests/integration.py
LUMEN_TEST_BROWSER=1 LUMEN_TEST_DIRECT_START=1 python3 apps/portal/tests/integration.py
LUMEN_TEST_FLATPAK=1 LUMEN_TEST_DIRECT_START=1 python3 apps/portal/tests/integration.py
python3 apps/portal/tests/live.py
```

The [integration test](tests/integration.py) creates a disposable user install
(including spaces in its path), private D-Bus and virtual KWin compositor. It
drives the **real native UI** with libei keyboard events and calls the installed
system portal frontend, not just the backend. Dependencies: KWin with virtual
outputs/EIS, libei, Python GI, xdg-desktop-portal, GTK backend, util-linux setpriv,
and fusermount3. No host graphical service is restarted.

Assertions cover native single/multiple files, directory/multiple-directory
selection, directory and location navigation, glob and MIME filters, scrolling,
escaped/non-UTF-8 filenames, Escape, concurrent requests, and frontend Close.
GTK tests check a new SaveFile URI without writing a file, custom choice results,
and SaveFile/SaveFiles Close cleanup on both backend names. The direct-start run
forces D-Bus activation failure and checks that the fallback frontend disappears
when its simulated session parent exits. Unit tests cover thumbnail dimensions
and premultiplied alpha, Chromium globs, safe hit bounds, and URI escaping.

The optional [browser smoke test](tests/browser.py) uses an installed Chromium
binary with a disposable profile and local HTML file input. CDP opens the input;
real keyboard input selects a file through the native picker; the page must
receive `upload.txt`. This test uses `--no-sandbox` on the isolated test profile,
not a production browser session. `LUMEN_TEST_CHROMIUM` overrides the binary path.
`LUMEN_TEST_FLATPAK=1` instead launches the installed system Chromium Flatpak
with its sandbox enabled and a disposable profile. Only the profile and HTML
page are shared; the native picker selects an unshared host fixture. Assertions
require a document-portal URI and that the browser reads the fixture's contents.
`LUMEN_TEST_BUILD_DIR` selects an alternative binary directory (e.g. release).

The [live routing smoke](tests/live.py) briefly shows a disposable Flatpak browser
and picker on the current desktop. It verifies that the current backend owns the
picker process and closing that browser cancels it. It injects no host input,
does not select a file, and never uses the user's browser profile. The isolated
test also verifies backend cleanup when its virtual compositor exits.

## Current limits

- Native open does not yet attach to the supplied foreign parent window or
  enforce its requested modal relationship. GTK fallback receives these options.
- MIME filtering uses the installed shared-mime-info filename globs; it does not
  sniff file contents or resolve every MIME alias.
- GTK batch-save acceptance/rename behavior is delegated unchanged; the test
  verifies its cancellation lifecycle, not batch acceptance or overwrite prompts.
- The input integration tests use keyboard interaction. Mouse hit bounds are
  unit-tested; physical mouse, touch and multi-monitor placement are not covered.
- Photopea itself is not covered. The live smoke checks routing/cancellation;
  file-read/document export requires the separate isolated Flatpak test.

## Live verification (2026-10-26)

The old backend survived a previous session and ran a replaced executable.
After the subsequent login, the backend was refreshed alone from PID 2193 to
19413. The compositor (2005), frontend (2092), GTK (2136), and documents (2118)
kept their PIDs. The frontend exposes FileChooser v4; the existing Chromium
sandbox can query both that interface and the document mount point.
`tests/live.py` passed native picker appearance and browser-close cancellation
using the real installed Chromium Flatpak and a disposable profile.

Workspace unit tests/release build and isolated native/GTK chooser assertions
passed. The optional private Flatpak test launched the sandbox and native picker,
but its automated selection did not produce a browser upload result within the
timeout. End-to-end file reading/document export therefore remains **unverified**;
the document-export assertion has not passed. The backend's display-disconnect
exit message was observed when the private compositor shut down.

## Official references consulted

- [Backend FileChooser interface](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.FileChooser.html)
- [Backend Request lifecycle](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.Request.html)
- [Desktop-specific portal configuration](https://flatpak.github.io/xdg-desktop-portal/docs/portals.conf.html)
- [1.22.1 discovery implementation](https://github.com/flatpak/xdg-desktop-portal/blob/1.22.1/src/xdp-portal-config.c)
- [Chromium portal file chooser](https://chromium.googlesource.com/chromium/src/+/main/ui/shell_dialogs/select_file_dialog_linux_portal.cc)
