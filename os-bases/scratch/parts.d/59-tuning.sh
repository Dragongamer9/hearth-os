# LACT (MIT), a graphics card's fans, power and clocks: only its helper, without its window, since Task Manager's Tuning page talks to it
# (hearth-gputune). Off until somebody changes something there, with a password. After 58-programs. Sourced by build.sh.
read -r _ tu_v tu_u tu_s < <(grep '^lact ' "$here/parity/source.list")
if [ ! -x "$sys/usr/bin/lact" ] || [ "$(cat "$sys/.built-lact-by-part" 2>/dev/null)" != "$tu_v $tu_s" ]; then
  mkdir -p "$out/downloads"; f="$out/downloads/lact-$tu_v.tar.gz"; [ -f "$f" ] || curl -fsSL --retry 5 --retry-all-errors -o "$f" "$tu_u"
  echo "$tu_s  $f" | sha256sum -c --quiet - || { echo "error: LACT isn't what was recorded"; exit 1; }
  rm -rf "$out/src-lact"; mkdir -p "$out/src-lact"; tar xf "$f" -C "$out/src-lact" --strip-components=1
  # (CT and cbuild: build.sh, as greetd is built)
  BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$sys -I$sys/usr/include" cbuild "$out/src-lact/Cargo.toml" --locked -p lact --no-default-features --features=nvidia > "$out/lact.log" 2>&1 \
    || { echo "error: LACT didn't build:"; grep -B2 -A12 -E '^error' "$out/lact.log" | head -60 || true; tail -5 "$out/lact.log"; exit 1; }
  install -m755 "$out/target-c/$CT/release/lact" "$sys/usr/bin/lact"; echo "$tu_v $tu_s" > "$sys/.built-lact-by-part"
fi
install -m755 "$sys/usr/bin/lact" "$root/bin/lact"; "$pr_strip" "$root/bin/lact"
if [ -n "$(readelf -d "$root/bin/lact" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | while read -r l; do [ -e "$root/usr/lib/$l" ] || echo "$l"; done)" ]; then echo "error: LACT misses libraries"; exit 1; fi
printf '[Unit]\nDescription=LACT, for a graphics card tuned in Task Manager\nAfter=dbus.service\n\n[Service]\nExecStart=/usr/bin/lact daemon\nNice=-10\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=multi-user.target\n' > "$root/usr/lib/systemd/system/lactd.service"
pr_size "tuning (LACT)"
