#!/usr/bin/env bash
# "Update to Brackhorn" as one file that's opened with a double click on Hearth OS (the owner, Jan 2, 2027: nobody should have to type it in Terminal).
#   appimage.sh APP.tar.gz VERSION OUT.AppImage        APP.tar.gz: pack.sh's. Needs mksquashfs.
# What starts it is AppImage's own runtime (github.com/AppImage/type2-runtime, MIT), fetched with its checksum.
set -euo pipefail
app="$(realpath "$1")"; ver="$2"; out="$(realpath -m "$3")"; t="$(mktemp -d)"; trap 'rm -rf "${t:?}"' EXIT; cd "$t"
curl -fsSL -o runtime https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  runtime" | sha256sum -c --quiet -
mkdir d; tar xzf "$app" -C d; mv d/brackhorn-update d/app; cp d/app/brackhorn-update.png d/; cp d/brackhorn-update.png d/.DirIcon
cat > d/brackhorn-update.desktop <<D
[Desktop Entry]
Type=Application
Name=Update to Brackhorn
Comment=Move this PC to Brackhorn, and back if you like
Exec=AppRun
Icon=brackhorn-update
Categories=System;
X-AppImage-Version=$ver
D
cat > d/AppRun <<'R'
#!/bin/sh
# "Update to Brackhorn" as one file to open. What it does to the PC runs as the administrator, who can't read a file that's only open for the person,
# so it's put into the person's own folder first and opened from there.
set -e
here="$(dirname "$(readlink -f "$0")")"; data="${XDG_DATA_HOME:-$HOME/.local/share}"; to="$data/brackhorn-update"
mkdir -p "$data"; rm -rf "$to.new"; cp -r "$here/app" "$to.new"; chmod -R u+rwX,go+rX "$to.new"
rm -rf "$to.old"; [ ! -e "$to" ] || mv "$to" "$to.old"; mv "$to.new" "$to"; rm -rf "$to.old"
unset APPIMAGE APPDIR ARGV0 OWD
exec "$to/install" "$@"
R
chmod 755 d/AppRun; mksquashfs d fs -root-owned -noappend -comp zstd -quiet -no-progress; cat runtime fs > "$out"; chmod 755 "$out"; ls -la "$out"
