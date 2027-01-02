# Hearth's apps and what other people's apps stand on: apps/README.md. Run by build.sh ($root, $sys, $out, $here, cbuild).
# Nothing here stops the system from being made: a piece that isn't there is said, and the checks (checks.d/50-apps.sh)
# are what fail.
ap_repo="$(cd "$here/../.." && pwd)"
ap_strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
ap_warn() { echo "::warning title=Apps::$*"; }
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"

# ---- 1. Libraries' own folders, programs and data (recipes/list.d/50-apps.list); the .so files are in already.
ap_dir() { local d; for d in "$@"; do [ -d "$sys/$d" ] && mkdir -p "$root/$d" && cp -a "$sys/$d/." "$root/$d/"; done; return 0; }
ap_bin() { local b; for b in "$@"; do if [ -e "$sys/usr/bin/$b" ]; then cp -a "$sys/usr/bin/$b" "$root/bin/"; else ap_warn "$b isn't built"; fi; done; return 0; }
ap_dir usr/lib/gstreamer-1.0 usr/lib/gdk-pixbuf-2.0 usr/lib/gtk-3.0 usr/lib/gio usr/lib/pulseaudio usr/lib/webkit2gtk-4.1 \
  usr/share/mime usr/share/icons usr/share/glib-2.0/schemas usr/share/themes usr/share/gstreamer-1.0 usr/share/gst-plugins-base \
  usr/share/flatpak usr/share/xdg-desktop-portal usr/share/defaults usr/share/gnupg etc/flatpak etc/gtk-3.0
# (only what's this part's: the other parts took some of theirs out again on purpose)
mkdir -p "$root/usr/libexec" "$root/etc/profile.d" "$root"/usr/share/dbus-1/{services,system-services,system.d} "$root"/usr/share/polkit-1/{actions,rules.d}
# (gio-launch-desktop: GLib starts every app through it. Without it "Open with", gtk-launch and a browser's downloads did nothing.)
[ -x "$sys/usr/libexec/gio-launch-desktop" ] || ap_warn "gio-launch-desktop isn't built (GLib): no program can open another"
for f in "$sys"/usr/libexec/{gio-launch-desktop,xdg-,flatpak-,at-spi,gstreamer-1.0,webkit2gtk,dbus-daemon-launch-helper,gpg,keyboxd,scdaemon,revokefs}*; do [ -e "$f" ] && cp -a "$f" "$root/usr/libexec/"; done
for d in dbus-1/services dbus-1/system-services dbus-1/system.d polkit-1/actions polkit-1/rules.d; do for f in "$sys/usr/share/$d"/*{lat,ortal,a11y,atspi}*; do [ -f "$f" ] && cp -a "$f" "$root/usr/share/$d/"; done; done
[ -f "$sys/etc/profile.d/flatpak.sh" ] && cp -a "$sys/etc/profile.d/flatpak.sh" "$root/etc/profile.d/"
rm -rf "$root/usr/libexec/installed-tests" "$root/usr/share/glib-2.0/codegen" "$root/usr/share/icons/Adwaita/cursors.src"
ap_bin ffmpeg ffprobe gst-launch-1.0 gst-inspect-1.0 gst-play-1.0 gst-discoverer-1.0 gio gdbus gsettings glib-compile-schemas gdk-pixbuf-query-loaders \
  update-mime-database update-desktop-database desktop-file-validate desktop-file-install gtk-update-icon-cache gtk-launch notify-send \
  gpg gpgv gpgconf gpg-agent gpg-connect-agent gpgsm ostree flatpak xdg-dbus-proxy fusermount3 appstreamcli bsdtar wf-recorder
[ -x "$sys/usr/bin/bwrap" ] && cp -a "$sys/usr/bin/bwrap" "$root/bin/" || ap_warn "bubblewrap isn't built (the games part): Flatpak apps can't start"
# FUSE: an AppImage mounts itself as you, which needs fusermount3 to be root's (setuid); the older name is the same program.
if [ -e "$root/bin/fusermount3" ]; then
  chmod 4755 "$root/bin/fusermount3"; ln -sfn fusermount3 "$root/bin/fusermount"
  mkdir -p "$root/etc" && printf '# FUSE (AppImages, phones and network folders)\nuser_allow_other\n' > "$root/etc/fuse.conf"
fi
# Programs the apps look for in /usr/lib/gnupg and Flatpak's settings.
mkdir -p "$root/etc/flatpak/remotes.d" "$root/etc/xdg" "$root/usr/share/applications"
# Flathub, as on Debian, for everyone, with its own signing key inside (Flatpak checks every app against it).
if [ -f "$here/apps/flathub.flatpakrepo" ]; then cp "$here/apps/flathub.flatpakrepo" "$root/etc/flatpak/remotes.d/flathub.flatpakrepo"
else   # (only until the first build has said what it holds: then it's kept here, so the key can't change by itself)
  curl -fsSL --retry 3 -o "$root/etc/flatpak/remotes.d/flathub.flatpakrepo" https://dl.flathub.org/repo/flathub.flatpakrepo && { echo "FLATHUB-FILE-BEGIN"; cat "$root/etc/flatpak/remotes.d/flathub.flatpakrepo"; echo; echo "FLATHUB-FILE-END"; } || ap_warn "Flathub's file couldn't be fetched"
fi

# "For everyone on this PC" in the Store: Flatpak's helper, started by the message bus when asked, polkit asking first. The
# bus starts it through its own small program, which needs to be root's; the helper downloads as an account of its own.
[ -f "$root/usr/libexec/dbus-daemon-launch-helper" ] && chmod 4755 "$root/usr/libexec/dbus-daemon-launch-helper"
if [ -f "$root/usr/libexec/flatpak-system-helper" ] && ! grep -q '^flatpak:' "$root/etc/passwd"; then
  ap_id=200; while grep -q "^[^:]*:[^:]*:$ap_id:" "$root/etc/passwd" "$root/etc/group"; do ap_id=$((ap_id + 1)); done
  printf 'flatpak:x:%s:%s:Flatpak downloads for everyone:/:/bin/false\n' $ap_id $ap_id >> "$root/etc/passwd"; printf 'flatpak:x:%s:\n' $ap_id >> "$root/etc/group"
  [ -f "$root/etc/shadow" ] && printf 'flatpak:!:20000::::::\n' >> "$root/etc/shadow"
fi

# The system's own Flatpak folder with Flathub in it, made at start when it isn't there yet (without one, Flatpak won't start any
# app, not even one that's only yours). Hearth's Debian edition runs the same program at start; Bazaar isn't put in by itself here.
if [ -x "$root/bin/flatpak" ]; then
  install -Dm755 "$ap_repo/os/system_files/usr/libexec/nimbus/hearth-flatpak-setup" "$root/usr/libexec/nimbus/hearth-flatpak-setup"
  cp "$here/apps/flatpak.service" "$root/etc/hearth/services/flatpak.service"
fi

# Things made from what's installed. The programs are Hearth's own, run with Hearth's own loader (this machine is x86-64 too).
ap_run() { local p="$1"; shift; "$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$p" "$@"; }
[ -d "$root/usr/share/glib-2.0/schemas" ] && ap_run "$sys/usr/bin/glib-compile-schemas" "$root/usr/share/glib-2.0/schemas" 2>&1 | tail -3
# gdk-pixbuf's list of picture kinds (SVG: librsvg), with the folder it has once installed.
if ls "$root"/usr/lib/gdk-pixbuf-2.0/*/loaders/*.so >/dev/null 2>&1; then
  ap_pb="$(ls -d "$root"/usr/lib/gdk-pixbuf-2.0/*/ | head -1)"
  ap_run "$sys/usr/bin/gdk-pixbuf-query-loaders" "$ap_pb"loaders/*.so 2>/dev/null | sed "s#$root##g" > "$ap_pb/loaders.cache" || true
fi
# GIO's list of what its modules do (glib-networking: web pages' https).
if [ -d "$root/usr/lib/gio/modules" ] && [ -x "$sys/usr/bin/gio-querymodules" ]; then ap_run "$sys/usr/bin/gio-querymodules" "$root/usr/lib/gio/modules" || true; fi

# ---- 2. Hearth's apps. Built once and kept in the sysroot (so BUILT carries them), again when anything in hosts/ changes.
. "$here/apps/build-apps.sh"

# In: the program, its start, only when every library it needs is here.
mkdir -p "$root/usr/libexec/hearth/apps" "$root/usr/share/hearth/checks"
install -m755 "$ap_repo/os/system_files/usr/libexec/hearth/hearth-part" "$root/usr/libexec/hearth/hearth-part"
ap_missing() { readelf -d "$1" 2>/dev/null | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | while read -r l; do [ -e "$root/usr/lib/$l" ] || printf '%s ' "$l"; done; }
: > "$root/usr/share/hearth/checks/apps.txt"
ap_in=(); ap_out=()
while read -r b dir p k start; do
  ap_have "$b" || { ap_out+=("$b"); continue; }
  m="$(ap_missing "$ap_kept/$b")"
  if [ -n "$m" ]; then ap_warn "$b can't start here (no $m): left out"; ap_out+=("$b"); continue; fi
  if [ "$start" = shell ]; then
    # Hearth Files' file work: Mantel's folder has the Python one, which does everything; the Rust one only stands in
    # where that isn't there (hosts/hearth-files-rs/PARITY.md: not complete yet).
    s="$root/usr/share/nimbus/desktop"; [ -e "$s/shell/$b" ] || install -Dm755 "$ap_kept/$b" "$s/shell/$b"
    [ -e "$s/theme/palettes.json" ] || install -Dm644 "$ap_repo/hosts/linux/desktop/theme/palettes.json" "$s/theme/palettes.json"
    ap_in+=("$b"); continue
  fi
  if [ "$start" = nimbus ]; then
    install -Dm755 "$ap_kept/$b" "$root/usr/lib/nimbus/nimbus"
    install -m755 "$here/apps/nimbus-start" "$root/bin/nimbus"; ap_in+=("nimbus"); echo "nimbus $k" >> "$root/usr/share/hearth/checks/apps.txt"; continue
  fi
  rm -f "$root/bin/$b"
  if [ "$start" = part ]; then
    install -m755 "$ap_kept/$b" "$root/usr/libexec/hearth/apps/$b"
    # The Hearth Store's two-line start (as os-bases/peppermint/build.sh writes it).
    printf '#!/bin/sh\n# Hearth %s: the Hearth Store'"'"'s newer copy when one is installed (hearth-part), else the built-in program.\n[ -n "$HOME" ] && [ -e "$HOME/.local/share/hearth/parts/%s/part.json" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run %s /usr/libexec/hearth/apps/%s "$@"\nexec /usr/libexec/hearth/apps/%s "$@"\n' "$b" "$b" "$b" "$b" "$b" > "$root/bin/$b"
    chmod 755 "$root/bin/$b"
  else
    install -m755 "$ap_kept/$b" "$root/bin/$b"
  fi
  ap_in+=("$b"); echo "$b $k" >> "$root/usr/share/hearth/checks/apps.txt"
done < <(ap_list)
# Every app in the list is in, or there's no system: one that didn't build was only a warning, and the one from before went in without a word
# (run 52851222891, hearth-files-rs).
[ ${#ap_out[@]} = 0 ] || { echo "::error title=Apps::not in the system: ${ap_out[*]} (why: the warnings above)"; exit 1; }
# The terminal speaks C:\\ (dir, copy, cd C:\\...): the Windows commands, with hearth-win for the paths.
if [ -x "$root/bin/hearth-win" ]; then
  install -Dm644 "$ap_repo/os/system_files/usr/share/hearth/shell/windows-commands.bash" "$root/usr/share/hearth/shell/windows-commands.bash"
  grep -qs windows-commands "$root/etc/bash.bashrc" || printf '%s\n' '# Hearth from scratch: every interactive shell' '[ -r /usr/share/hearth/shell/windows-commands.bash ] && . /usr/share/hearth/shell/windows-commands.bash' >> "$root/etc/bash.bashrc"
fi
# Whose terminal it is and where it is (bash's own says only its version). Yours, in ~/.bashrc, comes after it.
grep -qs 'Hearth: the prompt' "$root/etc/bash.bashrc" || cat >> "$root/etc/bash.bashrc" <<'P'
# Hearth: the prompt
# C:\Users\me> while the terminal speaks C:\ (Settings turns that off), you@pc:~$ otherwise.
case "${PS1:-}" in '\s-\v\$ ') if declare -F __hearth_at >/dev/null && [ "$EUID" != 0 ]; then PS1='$(__hearth_at)> '; fi ;; esac
case "${PS1:-}" in '\s-\v\$ ') PS1='\[\e[1;33m\]\u@\h\[\e[0m\]:\[\e[1;34m\]\w\[\e[0m\]\$ ' ;; esac
P
# One program, several apps.
[ -x "$root/bin/hearth-time" ] && for a in clock calendar notes weather; do ln -sfn hearth-time "$root/bin/hearth-$a"; done
if [ -x "$root/bin/hearth-office" ]; then DESTDIR="$root" sh -c 'mkdir -p "$1" && cp "$2" "$3" "$1/" && sh "$1/install.sh"' - "$out/office" "$ap_kept/hearth-office" "$ap_repo/hosts/hearth-office/linux/install.sh" | tail -1; fi
echo "::notice title=Hearth's apps::in: ${ap_in[*]} · not in: ${ap_out[*]:-none}"

# ---- 3. Hearth Browser: Mozilla's own Firefox (unchanged; Mozilla only publishes it built), checked against Mozilla's
# signature and the sha256 written down in apps/firefox, with Hearth's settings over it: exactly as the Debian edition does.
ap_ffv="$(awk '$1=="version"{print $2}' "$here/apps/firefox")"; ap_ffs="$(awk '$1=="sha256"{print $2}' "$here/apps/firefox")"
mkdir -p "$root/usr/lib/hearth-browser" "$root/usr/share/hearth-browser"
cp -a "$ap_repo/os/system_files/usr/share/hearth-browser/." "$root/usr/share/hearth-browser/"
install -m755 "$ap_repo/os/system_files/usr/bin/hearth-browser" "$root/bin/hearth-browser"
ap_ff="$sys/.firefox"
if [ ! -f "$ap_ff/hearth-firefox.json" ] || { [ "$ap_ffv" != latest ] && ! grep -q "\"version\": \"$ap_ffv\"" "$ap_ff/hearth-firefox.json"; }; then
  if [ "$ap_ffv" = latest ]; then ap_ffv=""; fi
  HEARTH_FIREFOX_VERSION="$ap_ffv" python3 "$root/usr/share/hearth-browser/install-firefox" "$ap_ff" || ap_warn "Firefox couldn't be put in"
fi
if [ -f "$ap_ff/hearth-firefox.json" ]; then
  ap_got="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d["version"], d["sha256"], "signed by Mozilla" if d["signed"] else "NOT signature-checked")' "$ap_ff/hearth-firefox.json")"
  if [ "$ap_ffs" != first ] && [ "$ap_ffs" != "$(echo "$ap_got" | cut -d' ' -f2)" ]; then echo "::error::Firefox isn't what apps/firefox says ($ap_got)"; exit 1; fi
  rm -rf "$root/usr/lib/hearth-browser/firefox"; cp -a "$ap_ff" "$root/usr/lib/hearth-browser/firefox"
  python3 "$root/usr/share/hearth-browser/install-firefox" --apply "$root/usr/lib/hearth-browser/firefox"
  ap_m=""; for f in firefox libxul.so; do ap_m+="$(ap_missing "$root/usr/lib/hearth-browser/firefox/$f" | tr ' ' '\n' | while read -r l; do [ -z "$l" ] || [ -e "$root/usr/lib/hearth-browser/firefox/$l" ] || printf '%s ' "$l"; done)"; done
  echo "::notice title=Hearth Browser::Firefox $ap_got · libraries it still misses: ${ap_m:-none}"
fi

# ---- 4. The app menu, icons, what opens what.
cp "$here"/apps/applications/*.desktop "$root/usr/share/applications/"
cp "$ap_repo"/hosts/hearth-tools/desktop/hearth-*.desktop "$root/usr/share/applications/"
for f in "$ap_repo"/os/system_files/usr/share/applications/hearth-*.desktop; do
  # Only the entries of apps that are in: a Store app's comes with it when you Get it (red flag 15).
  case "$(basename "$f")" in hearth-cosmic-*|hearth-kwin-*|hearth-gamemode.desktop) continue ;; esac
  cp "$f" "$root/usr/share/applications/"
done
# The early entries build.sh wrote for the same programs go: the ones above have Hearth's icons and file types.
rm -f "$root"/usr/share/applications/hearth-{files-app,settings-app,store-app,notes-app,resmon-app,capture-app,task-manager}.desktop
for b in hearth-capture hearth-screenshot hearth-filemanager hearth-settings hearth-resmon hearth-restore hearth-reliability hearth-winapps hearth-install-package hearth-send-to-tv hearth-get-claude hearth-claude hearth-mantel-ipc; do
  [ -f "$ap_repo/os/system_files/usr/bin/$b" ] && install -m755 "$ap_repo/os/system_files/usr/bin/$b" "$root/bin/$b"
done
# An entry whose program isn't here goes (nothing in the menu that does nothing: red flag 17).
for f in "$root"/usr/share/applications/hearth-*.desktop; do
  e="$(sed -n 's/^TryExec=//p' "$f" | head -1)"; [ -n "$e" ] || e="$(sed -n 's/^Exec=\(env \([A-Z_]*=[^ ]* \)*\)\{0,1\}\([^ ]*\).*/\3/p' "$f" | head -1)"
  case "$e" in python3|quickshell) continue ;; esac
  [ -e "$root/bin/$(basename "$e")" ] || { echo "no $e: $(basename "$f") left out"; rm -f "$f"; }
done
for svg in "$ap_repo"/branding/icons/apps/*.svg; do [ -f "$svg" ] && install -Dm644 "$svg" "$root/usr/share/icons/hicolor/scalable/apps/$(basename "$svg")"; done
for dir in "$ap_repo"/branding/icons/png/*x*; do
  [ -d "$dir" ] || continue
  mkdir -p "$root/usr/share/icons/hicolor/$(basename "$dir")/apps" && cp "$dir"/*.png "$root/usr/share/icons/hicolor/$(basename "$dir")/apps/"
done
# Family and friends names a picture that only some icon themes have: the first of these that's here.
f="$root/usr/share/applications/hearth-family.desktop"
if [ -f "$f" ]; then for i in preferences-remote-desktop system-users preferences-system-users hearth-generic-app; do
  [ -n "$(find "$root/usr/share/icons" -name "$i.svg" -print -quit)" ] && { sed -i "s/^Icon=.*/Icon=$i/" "$f"; break; }; done; fi
# File kinds (shared-mime-info), the entries' list, the icons' lists: made with Hearth's own programs.
if [ -x "$sys/usr/bin/update-mime-database" ]; then ap_run "$sys/usr/bin/update-mime-database" "$root/usr/share/mime" >/dev/null 2>&1 || ap_warn "the file kinds' database wasn't made"; fi
if [ -x "$sys/usr/bin/update-desktop-database" ]; then ap_run "$sys/usr/bin/update-desktop-database" -q "$root/usr/share/applications" || true; fi
if [ -x "$sys/usr/bin/gtk-update-icon-cache" ]; then for t in hicolor Adwaita; do [ -d "$root/usr/share/icons/$t" ] && ap_run "$sys/usr/bin/gtk-update-icon-cache" -q -f -t "$root/usr/share/icons/$t" || true; done; fi
# Hearth's apps are the default for what they open (hearth-system, as on Debian); your own choices come first.
# It leaves out an app whose TryExec isn't there, and looks for that on the machine it runs on, which is the build machine here: so it
# reads copies without that line (the entries of apps that aren't in are gone already).
ap_d="$out/defaults-root"; rm -rf "$ap_d"; mkdir -p "$ap_d/usr/share/applications" "$ap_d/etc/xdg"
for f in "$root"/usr/share/applications/*.desktop; do sed '/^TryExec=/d' "$f" > "$ap_d/usr/share/applications/$(basename "$f")"; done
PYTHONDONTWRITEBYTECODE=1 python3 "$ap_repo/hosts/linux/desktop/shell/hearth-system" defaults-system "$ap_d" > "$out/defaults.json" \
  && cp "$ap_d/etc/xdg/nimbus-mimeapps.list" "$root/etc/xdg/" && cp "$ap_d/usr/share/applications/mimeapps.list" "$root/usr/share/applications/" && echo "::notice title=Default apps::$(cut -c1-900 "$out/defaults.json")" || ap_warn "the default apps weren't written"
cp -a "$ap_repo/os/system_files/etc/xdg/nimbus-xdg-terminals.list" "$root/etc/xdg/"
# What's on somebody new's dock (hearth-desk).
printf '# On the dock of somebody new, the ones that are installed (hearth-desk).\nhearth-files\nhearth-browser\nhearth-store\nhearth-settings\nhearth-terminal\n' > "$root/usr/share/hearth/default-pins"
# The Hearth Store's list of apps.
mkdir -p "$root/usr/share/hearth" && cp -a "$ap_repo/os/system_files/usr/share/hearth/store" "$ap_repo/os/system_files/usr/share/hearth/app-kinds.json" "$root/usr/share/hearth/"
[ -f "$root/usr/share/nimbus/app-signing.pub" ] || install -Dm644 "$ap_repo/os/system_files/usr/share/nimbus/app-signing.pub" "$root/usr/share/nimbus/app-signing.pub"

# What runs quietly behind them once you're signed in, as on Debian: the Store's daily look for updates, and alarms, timers and
# calendar reminders with the apps closed.
ap_u="$root/usr/lib/systemd/user"; mkdir -p "$ap_u/timers.target.wants" "$ap_u/default.target.wants"
if [ -e "$root/bin/hearth-store-app" ]; then
  cp "$ap_repo"/os/system_files/usr/lib/systemd/user/hearth-store-check.{service,timer} "$ap_u/"; ln -sfn ../hearth-store-check.timer "$ap_u/timers.target.wants/hearth-store-check.timer"
fi
if [ -e "$root/bin/hearth-time" ]; then
  printf '[Unit]\nDescription=Hearth Clock alarms and timers, Calendar reminders and the weather summary\n\n[Service]\nExecStart=/usr/bin/hearth-time --service\nRestart=on-failure\nRestartSec=5\nNice=5\n\n[Install]\nWantedBy=default.target\n' > "$ap_u/hearth-time.service"
  ln -sfn ../hearth-time.service "$ap_u/default.target.wants/hearth-time.service"
fi

# Hearth Link (your devices paired, sync, Send to TV), with every sign-in as on Debian: the same service (os-bases/peppermint/build.sh).
if [ -x "$root/bin/hearth-link" ]; then
  printf '[Unit]\nDescription=Hearth Link (your Hearth devices: sync and game copies)\n\n[Service]\nExecStart=/usr/bin/hearth-link serve\nRestart=on-failure\nRestartSec=3\nNice=10\nCPUWeight=20\nIOWeight=20\nIOSchedulingClass=best-effort\nIOSchedulingPriority=7\n\n[Install]\nWantedBy=default.target\n' > "$ap_u/hearth-link.service"
  ln -sfn ../hearth-link.service "$ap_u/default.target.wants/hearth-link.service"
fi

# ---- 5. The portals: files through Hearth Files, pictures of the screen and screen sharing through wlroots' own, the rest GTK's.
mkdir -p "$root/usr/share/xdg-desktop-portal/portals" "$root/usr/share/dbus-1/services"
cp "$ap_repo"/os/system_files/usr/share/xdg-desktop-portal/portals/*.portal "$root/usr/share/xdg-desktop-portal/portals/"
cp "$ap_repo"/os/system_files/usr/share/dbus-1/services/*.service "$root/usr/share/dbus-1/services/"
printf '[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.ScreenCast=wlr\norg.freedesktop.impl.portal.Screenshot=wlr\norg.freedesktop.impl.portal.FileChooser=hearth\n' > "$root/usr/share/xdg-desktop-portal/nimbus-portals.conf"

# ---- 6. What the checks use (checks.d/50-apps.sh).
cp "$here"/apps/checks/* "$root/usr/share/hearth/checks/"

# ---- 7. Libraries lose the notes only programmers read (their sizes more than halve); nothing they do changes.
ap_before="$(du -sm "$root/usr" | cut -f1)"
find "$root/usr/lib" "$root/usr/libexec" "$root/bin" -type f \( -name '*.so*' -o -perm -u+x \) ! -path '*/hearth-browser/*' ! -path '*/lib/modules/*' ! -path '*/lib/firmware/*' -print0 \
  | while IFS= read -r -d '' f; do [ "$(head -c4 "$f" | od -An -tx1 | tr -d ' \n')" = 7f454c46 ] && { m="$(stat -c %a "$f")"; "$ap_strip" --strip-unneeded "$f" 2>/dev/null && chmod "$m" "$f"; }; done || true
echo "::notice title=Sizes::the system's /usr: $ap_before MB, $(du -sm "$root/usr" | cut -f1) MB with the libraries stripped · Firefox $(du -sm "$root/usr/lib/hearth-browser" | cut -f1) MB · Hearth's apps $(du -smc "$root/usr/libexec/hearth/apps" | tail -1 | cut -f1) MB"
