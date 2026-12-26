#!/usr/bin/env bash
# The quick way to try this part: its programs put over the system an earlier run built, instead of making the whole system again (the
# whole build, scratch-base.yml, is what counts). As root.   over.sh OUT COMMIT-OF-THAT-RUN
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"; repo="$(cd "$here/../.." && pwd)"; out="$(realpath "$1")"; root="$out/root"; sys="$out/sysroot"
CT=x86_64-unknown-linux-gnu; eval "$(sed -n '/^cbuild() {/,/^}/p' "$here/build.sh")"
# What the other parts copy of everything in the groundwork (10-qt, 30-session, 50-apps, 60-devices).
cp -a "$sys"/usr/lib/*.so* "$root/usr/lib/"
install -m755 "$sys/usr/bin/quickshell" "$root/bin/quickshell"; "$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/bin/quickshell"
for d in plugins qml; do cp -a "$sys/usr/lib/qt6/$d/." "$root/usr/lib/qt6/$d/"; done
cp -a "$sys/usr/lib/gstreamer-1.0/." "$root/usr/lib/gstreamer-1.0/"; for b in ffmpeg ffprobe; do install -m755 "$sys/usr/bin/$b" "$root/bin/$b"; "$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/bin/$b"; done
for d in security gio; do cp -a "$sys/usr/lib/$d/." "$root/usr/lib/$d/"; done
"$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$sys/usr/bin/gio-querymodules" "$root/usr/lib/gio/modules"
cp "$sys"/usr/share/glib-2.0/schemas/*.xml "$root/usr/share/glib-2.0/schemas/"
"$sys/usr/lib/ld-linux-x86-64.so.2" --library-path "$sys/usr/lib" "$sys/usr/bin/glib-compile-schemas" "$root/usr/share/glib-2.0/schemas" 2>&1 | tail -2
cp "$sys"/usr/lib/udev/rules.d/*{libfprint,fprint,mtp}* "$root/usr/lib/udev/rules.d/" 2>/dev/null || true
[ -x "$sys/usr/libexec/hearth-disk/e4defrag" ] && install -m755 "$sys/usr/libexec/hearth-disk/e4defrag" "$root/bin/"
# This branch's Hearth: Mantel's helpers, root's, hearth-sys, the list and the checks.
git -C "$repo" diff --name-only --diff-filter=d "$2" HEAD | while read -r f; do
  case "$f" in hosts/linux/desktop/shell/*|hosts/linux/desktop/theme/*) to="usr/share/nimbus/desktop/${f#hosts/linux/desktop/}" ;; os/system_files/usr/*) to="${f#os/system_files/}" ;; *) continue ;; esac
  cp "$repo/$f" "$root/$to"; if head -c2 "$repo/$f" | grep -q '^#!'; then chmod 755 "$root/$to"; fi; echo "over: $to"; done
grep -rlIE '^#!' "$root/usr/libexec/nimbus" | while read -r f; do head -c2 "$f" | grep -q '^#!' && chmod 755 "$f"; done || true   # (as 10-qt.sh does)
cargo build --release --manifest-path "$here/services/hearth-sys/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target" 2>&1 | tail -1
install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-sys" "$root/bin/hearth-sys"
cargo build --release --manifest-path "$here/init/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target" 2>&1 | tail -1
install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-init" "$root/init"
for b in "$out"/target/x86_64-unknown-linux-musl/release/hearth-*; do n="$(basename "$b")"; if [ -f "$b" ] && [ -x "$b" ] && [ ! -L "$root/bin/$n" ] && [ -f "$root/bin/$n" ] && [ "$n" != hearth-sys ]; then install -m755 "$b" "$root/bin/$n"; fi; done
cp "$here"/services/user/*.service "$root/etc/hearth/user-services/"; for f in "$root"/etc/hearth/user-services/*.service; do [ "$(basename "$f")" = dbus.service ] || grep -q '^after *=' "$f" || printf 'after = dbus\n' >> "$f"; done
cp "$here/services/data/fun.hearth.System1.policy" "$root/usr/share/polkit-1/actions/"; cp "$here/qt/programs.list" "$root/usr/share/hearth/qt/"
eval "$(sed -n '/^svc_get() {/,/^}/p' "$here/parts.d/20-services.sh")"
# The apps built here since that run (parts.d/50-apps.sh puts them in).
for f in "$sys"/.apps/hearth*; do b="$(basename "$f")"; [ -x "$f" ] && [ "${b%.from}" = "$b" ] || continue
  if [ "$b" = hearth ]; then install -Dm755 "$f" "$root/usr/lib/nimbus/nimbus"; install -m755 "$here/apps/nimbus-start" "$root/bin/nimbus"; grep -qs '^nimbus ' "$root/usr/share/hearth/checks/apps.txt" || echo "nimbus web" >> "$root/usr/share/hearth/checks/apps.txt"
  elif [ -f "$root/usr/libexec/hearth/apps/$b" ]; then install -m755 "$f" "$root/usr/libexec/hearth/apps/$b"; fi; done
# shellcheck disable=SC1091
. "$here/parts.d/58-programs.sh"; . "$here/parts.d/59-hearth-services.sh"; . "$here/parts.d/59-more-programs.sh"; . "$here/parts.d/59-remap-mouse.sh"; . "$here/parts.d/59-tuning.sh"; . "$here/parts.d/59-recorder.sh"; . "$here/parts.d/96-readable.sh"; . "$here/parts.d/97-licenses.sh"; . "$here/parts.d/98-input-rights.sh"
rm -rf "$root"/usr/share/hearth/checks.d/*; cp "$here"/checks.d/{58-programs,59-hearth-services}.sh "$root/usr/share/hearth/checks.d/"; chmod 755 "$root"/usr/share/hearth/checks.d/*.sh
(cd "$root" && find . \( -path "./usr/share/hearth/proton/GE-*" -o -path "./usr/share/hearth/layers/*" \) -prune -o -print | cpio -o -H newc --quiet -R 0:0 | gzip -1) > "$out/initramfs.cpio.gz"; ls -la "$out/initramfs.cpio.gz"
