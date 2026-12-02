#!/bin/bash
# Builds hearth-labwc-im (the keyboard under the text: Hearth's input method on labwc) into OUT (default ./out).
# Needs a C compiler, pkg-config, wayland-scanner and libwayland-client; the protocol XML (wlroots'
# input-method-unstable-v2, MIT) is kept here. Built in CI only, never on the owner's machine.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=${1:-$HERE/out}
GEN=$(mktemp -d)
trap 'rm -rf "$GEN"' EXIT
mkdir -p "$OUT"
XML="$HERE/input-method-unstable-v2.xml"
wayland-scanner client-header "$XML" "$GEN/input-method-unstable-v2-client-protocol.h"
wayland-scanner private-code "$XML" "$GEN/input-method-unstable-v2-protocol.c"
cc -O2 -g -Wall -Wextra -Werror=implicit-function-declaration -Werror=incompatible-pointer-types -D_FORTIFY_SOURCE=2 -fstack-protector-strong \
  -I"$GEN" -o "$OUT/hearth-labwc-im" "$HERE/hearth-labwc-im.c" "$GEN/input-method-unstable-v2-protocol.c" $(pkg-config --cflags --libs wayland-client)
ls -l "$OUT/hearth-labwc-im"
