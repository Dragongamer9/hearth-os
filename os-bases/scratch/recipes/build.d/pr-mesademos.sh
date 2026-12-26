# Two of Mesa's demos: which OpenGL a program gets, in a Wayland window (eglinfo) and an X11 one (glxinfo). Only those two are compiled,
# by themselves: the project's own build wants GLU, which neither uses.
# (Their license is in each file, not one of its own.)
mkdir -p "$sys/usr/share/licenses/$name"; for f in src/egl/opengl/eglinfo.c src/xdemos/glxinfo.c; do sed -n '1,/\*\//p' $f; done > "$sys/usr/share/licenses/$name/LICENSE"; grep -qi 'permission is hereby granted' "$sys/usr/share/licenses/$name/LICENSE" || { echo "error: $name's license isn't where it was"; exit 1; }
g="$(find . -path '*glad/glad.h' | head -1)"; g="${g%/glad/glad.h}" # (what finds OpenGL's functions: in the project itself)
md() { # name source libraries...
  local n="$1" f="$2"; shift 2
  "$out/bin/hearth-gcc" -O2 -Isrc/util -I"$g" -o "$n" "$f" src/util/glinfo_common.c "$(find . -name glad.c | head -1)" "$@" > "$n.log" 2>&1 || {
    echo "error: $name: $n didn't build:"; grep -E -A4 'error|undefined' "$n.log" | cut -c1-300 | head -30; grep -n -B3 -A8 "$n" "$(dirname "$f")/meson.build"; find . -path "*glad*"; cat "$(find . -path "*glad/meson.build" | head -1)"; exit 1; }
  install -Dm755 "$n" "$sys/usr/bin/$n"; }
md eglinfo src/egl/opengl/eglinfo.c -lEGL -ldl
md glxinfo src/xdemos/glxinfo.c -lGL -lX11 -ldl
