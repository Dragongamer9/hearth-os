# The session's programs that aren't in recipes/: greetd and sudo-rs (Rust), Firebox and stock labwc, into $out/ses-bin (kept between
# runs). Sourced by parts.d/30-session.sh, and by the try-out (scratch-session-try.yml), with $out, $sys, $here, $repo, $ses, $sstrip, $CT and cbuild.
# a source checked against its recorded sha256, unpacked in $out/src-session/<name>
ses_get() {
  local v u s f d="$out/src-session/$1"
  read -r _ v u s < <(grep "^$1 " "$ses/sources.list")
  mkdir -p "$out/downloads" "$out/src-session"; f="$out/downloads/$1-$v.tar.gz"
  [ -f "$f" ] || curl -fsSL --retry 5 --retry-all-errors -o "$f" "$u"
  local got; got="$(sha256sum "$f" | cut -d' ' -f1)"
  if [ "$s" = first ]; then echo "::notice title=Not checked yet::$1 $v sha256 $got (write it into session/sources.list)" >&2
  elif [ "$s" != "$got" ]; then echo "error: $1 isn't what was recorded (sha256 $got, recorded $s)" >&2; exit 1; fi
  rm -rf "$d"; mkdir -p "$d"; tar xf "$f" -C "$d" --strip-components=1; echo "$d"
}

# --- greetd (signs people in) and sudo-rs, both Rust, on Hearth's PAM
if [ ! -x "$out/ses-bin/greetd" ] || [ ! -x "$out/ses-bin/sudo" ]; then
  mkdir -p "$out/ses-bin"
  g="$(ses_get greetd)"; s="$(ses_get sudo-rs)"
  for m in "$g" "$s"; do
    BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$sys -I$sys/usr/include" cbuild "$m/Cargo.toml" --locked > "$out/ses-$(basename "$m").log" 2>&1 || { echo "error: $(basename "$m") didn't build:"; grep -B2 -A12 -E '^error' "$out/ses-$(basename "$m").log" | head -60 || tail -30 "$out/ses-$(basename "$m").log"; exit 1; }
  done
  for b in greetd agreety; do install -m755 "$out/target-c/$CT/release/$b" "$out/ses-bin/$b"; done
  for b in sudo su visudo; do install -m755 "$out/target-c/$CT/release/$b" "$out/ses-bin/$b"; done
  "$sstrip" "$out"/ses-bin/{greetd,agreety,sudo,su,visudo}
fi
# --- the window managers: Firebox (hosts/firebox) as .github/scripts/firebox-build.sh builds it, and stock labwc, the way out
# when Firebox can't run. Each with its own wlroots inside; built again only when their source changes.
ses_wm() { # source folder, program, more settings
  local d="$1" b="$2"; shift 2
  (export PATH="$out/toolchain/bin:$PATH"; cd "$d" && rm -rf build && env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$out/meson-cross.ini" --buildtype=release --prefix=/usr --libdir=lib --default-library=static --wrap-mode=default \
    -Dman-pages=disabled -Dnls=disabled -Dxwayland=enabled -Dwlroots:examples=false -Dwlroots:renderers=gles2 -Dwlroots:backends=drm,libinput -Dwlroots:session=enabled -Dwlroots:xwayland=enabled -Dwlroots:werror=false \
    -Dpixman:tests=disabled -Dpixman:demos=disabled -Dpixman:gtk=disabled -Dpixman:libpng=disabled -Dlibxkbcommon:xkb-config-root=/usr/share/X11/xkb "$@" > setup.log 2>&1 \
    || { echo "error: $b's meson setup failed:"; grep -iE 'ERROR|found: NO' setup.log | tail -12; tail -15 setup.log; exit 1; }
   # pkg-config names programs (Xwayland) by where they are on this machine: by where they'll be.
   grep -rlIF "$sys/usr/" build --include='*.h' | xargs -r sed -i "s#$sys/usr/#/usr/#g"
   env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1 || { echo "error: $b didn't build:"; grep -E -A8 'error:|FAILED:|undefined reference' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -60; exit 1; }) || exit 1
  install -m755 "$d/build/$b" "$out/ses-bin/$b"; "$sstrip" "$out/ses-bin/$b"
  if grep -aoE "$sys/usr/[[:print:]]*" "$out/ses-bin/$b"; then echo "error: $b looks for things in the build machine's folders"; exit 1; fi
  for w in "$d"/subprojects/*/.git; do echo "$b was built with $(basename "$(dirname "$w")") $(git -C "$(dirname "$w")" describe --tags --always 2>/dev/null)"; done
}
want="$( (cd "$repo" && find hosts/firebox -type f -exec sha1sum {} + | sort; cat "$ses/sources.list" "$out/meson-cross.ini"; declare -f ses_wm) | sha1sum | cut -c1-16)"
if [ "$(cat "$out/ses-bin/wm-built-from" 2>/dev/null)" != "$want" ]; then
  rm -rf "$out/src-session/firebox"; mkdir -p "$out/src-session"; cp -a "$repo/hosts/firebox" "$out/src-session/firebox"
  # wlroots wants these newer than Hearth's own and would fetch whatever is newest today: named versions instead.
  pin() { printf '[wrap-git]\nurl = %s\nrevision = %s\ndepth = 1\n' "$2" "$3" > "$out/src-session/firebox/subprojects/$1.wrap"; }
  pin libdrm https://gitlab.freedesktop.org/mesa/drm.git libdrm-2.4.134
  pin libxkbcommon https://github.com/xkbcommon/libxkbcommon.git xkbcommon-1.11.0
  pin libliftoff https://gitlab.freedesktop.org/emersion/libliftoff.git v0.5.0
  ses_wm "$out/src-session/firebox" firebox --force-fallback-for=wlroots-0.20,scenefx-0.5,pixman-1 -Dscenefx:examples=false -Dscenefx:werror=false
  l="$(ses_get labwc)"
  # Its wlroots, and what that needs newer than Hearth's own: the same ones Firebox's build fetched.
  rm -rf "$l/subprojects"; cp -a "$out/src-session/firebox/subprojects" "$l/subprojects"
  ses_wm "$l" labwc --force-fallback-for=wlroots-0.20,pixman-1
  echo "$want" > "$out/ses-bin/wm-built-from"
fi
