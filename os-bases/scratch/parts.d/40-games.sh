# Games (README: "Games"): 32-bit programs, bubblewrap, a real bash, gamescope, Vulkan's tools, controllers' rights, the
# built-in Proton, and hearth-steam (which gets Steam from Valve when a person asks; Steam itself is never put in here).
repo="$here/../.."; R32="$sys/.i686/sysroot"
strip64="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
conf() { sed -n "s/^$1 = //p" "$here/games/versions.conf"; }
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
[ -e "$root/usr/sbin" ] || ln -sfn ../sbin "$root/usr/sbin"

# --- 32-bit: /usr/lib32, and the loader where every 32-bit program asks for it
if [ -e "$R32/usr/lib32/libc.so.6" ]; then
  rm -rf "$root/usr/lib32"; mkdir -p "$root/usr/lib32"
  cp -a "$R32"/usr/lib32/*.so* "$root/usr/lib32/"
  for d in dri gbm gconv spa-0.2 pipewire-0.3 alsa-lib pulseaudio; do if [ -d "$R32/usr/lib32/$d" ]; then cp -a "$R32/usr/lib32/$d" "$root/usr/lib32/"; fi; done
  # linker scripts (libc.so, libm.so) are for a compiler; a program only wants the .so.N
  find "$root/usr/lib32" -maxdepth 1 -name '*.so' -type f -size -4k -delete
  find "$root/usr/lib32" -type f -name '*.so*' -print0 | xargs -0 -r -n 50 "$sys/.i686/toolchain/bin/i686-hearth-linux-gnu-strip" --strip-unneeded 2>/dev/null || true
  ln -sfn usr/lib32 "$root/lib32"; ln -sf ../usr/lib32/ld-linux.so.2 "$root/lib/ld-linux.so.2"
  mkdir -p "$root/usr/share/vulkan/icd.d"
  cp "$R32"/usr/share/vulkan/icd.d/*.json "$root/usr/share/vulkan/icd.d/"
  grep -qxF lib32 "$root/.hidden" || echo lib32 >> "$root/.hidden"
  echo "::notice title=32-bit::$(du -sh "$root/usr/lib32" | cut -f1) in /usr/lib32; Vulkan: $(ls "$R32/usr/share/vulkan/icd.d" | tr '\n' ' ')"
else echo "::warning title=32-bit::not built: Steam can't start without it"; fi

# --- which OpenGL answers (libglvnd's lists: Mesa's; Nvidia's own comes with its part), Vulkan's layers
for d in glvnd vulkan gamescope libdecor hwdata; do if [ -d "$sys/usr/share/$d" ]; then mkdir -p "$root/usr/share/$d" && cp -a "$sys/usr/share/$d/." "$root/usr/share/$d/"; fi; done
rm -rf "$root/usr/share/vulkan/registry"

# --- programs
for b in bwrap gamescope gamescopereaper gamescopectl gamescopestream vulkaninfo; do
  if [ -e "$sys/usr/bin/$b" ]; then rm -f "$root/bin/$b"; cp -a "$sys/usr/bin/$b" "$root/bin/$b"; "$strip64" "$root/bin/$b" 2>/dev/null || true
  else echo "::warning title=Games::$b wasn't built"; fi
done
# /bin/bash is GNU's: Steam's, Proton's and their box's scripts are written for it. /bin/sh stays brush, as in the base.
if [ -x "$sys/usr/bin/bash" ]; then rm -f "$root/bin/bash"; cp -a "$sys/usr/bin/bash" "$root/bin/bash"; "$strip64" "$root/bin/bash"; fi
# glibc's own small tools Steam's scripts ask (which libraries are there, which languages).
for b in getconf getent iconv locale ldd; do if [ -e "$sys/usr/bin/$b" ] && [ ! -e "$root/bin/$b" ]; then cp -a "$sys/usr/bin/$b" "$root/bin/"; fi; done
# ldd asks each loader in its list, and glibc's build guessed the 32-bit one beside the 64-bit one in /usr/lib, where it isn't:
# every 32-bit program was "not a dynamic executable", and Steam said at each start that 32-bit libc.so.6 is missing (in a
# window that waits for a click, once GTK 3 is there).
if [ -e "$root/bin/ldd" ]; then
  sed -i 's|^RTLDLIST=.*|RTLDLIST="/lib/ld-linux.so.2 /lib64/ld-linux-x86-64.so.2"|' "$root/bin/ldd"
  grep -qx 'RTLDLIST="/lib/ld-linux.so.2 /lib64/ld-linux-x86-64.so.2"' "$root/bin/ldd" || { echo "error: ldd's list of loaders isn't where it was"; exit 1; }
fi
for d in sbin usr/sbin; do if [ -e "$sys/$d/ldconfig" ] && [ ! -e "$root/sbin/ldconfig" ]; then cp -a "$sys/$d/ldconfig" "$root/sbin/"; fi; done
# American English, which Steam asks for (the qt part makes it and the others; the same place).
if [ ! -d "$root/usr/lib/locale/en_US.utf8" ] && [ ! -e "$root/usr/lib/locale/locale-archive" ]; then
  mkdir -p "$root/usr/lib/locale"
  I18NPATH="$sys/usr/share/i18n" localedef --no-archive -c -i en_US -f UTF-8 "$root/usr/lib/locale/en_US.utf8" >/dev/null 2>&1 || true
fi
[ -d "$root/usr/lib/locale/en_US.utf8" ] || [ -e "$root/usr/lib/locale/locale-archive" ] || echo "::warning title=Games::no en_US.UTF-8 language"

# --- controllers: the person signed in may use them (udev, logind)
mkdir -p "$root/usr/lib/udev/rules.d" && cp "$here/games/60-hearth-controllers.rules" "$root/usr/lib/udev/rules.d/"

# --- the Proton Hearth OS has built in: Windows games and apps start offline and without Steam (hearth-proton-run). The same
# release and checksum as os-bases/peppermint/build.sh. Kept between runs of the build machine's copy ($out/downloads).
pv="$(conf proton.version)"; pd="$root/usr/share/hearth/proton"
if [ "$pv" != "$(sed -n 's/^GE_PROTON=//p' "$here/../peppermint/build.sh")" ]; then echo "error: games/versions.conf's Proton isn't Hearth OS's"; exit 1; fi
mkdir -p "$out/downloads" "$pd" "$root/usr/share/steam/compatibilitytools.d"
if [ "$(sha256sum "$out/downloads/$pv.tar.gz" 2>/dev/null | cut -d' ' -f1)" != "$(conf proton.sha256)" ]; then curl -fsSL --retry 5 -o "$out/downloads/$pv.tar.gz" "$(conf proton.url)"; fi
echo "$(conf proton.sha256)  $out/downloads/$pv.tar.gz" | sha256sum -c - >/dev/null || { echo "error: $pv isn't what was recorded"; exit 1; }
rm -rf "${pd:?}/$pv"; tar -xzf "$out/downloads/$pv.tar.gz" -C "$pd"; test -f "$pd/$pv/proton"
echo "::notice title=Proton::its own libraries: $(ls "$pd/$pv/files/lib" "$pd/$pv/files/lib/wine" | tr '\n' ' ')"
ln -sfn "/usr/share/hearth/proton/$pv" "$root/usr/share/steam/compatibilitytools.d/$pv"
# hearth-proton-run and its two Python parts: the qt part puts them in with the rest of Mantel; here too, so Proton never waits on it.
mkdir -p "$root/usr/share/nimbus/desktop/shell"
cp "$repo"/hosts/linux/desktop/shell/hearth_proton.py "$repo"/hosts/linux/desktop/shell/hearth_proton_run.py "$repo"/hosts/linux/desktop/shell/hearth_settings_io.py "$root/usr/share/nimbus/desktop/shell/"
cp "$repo/os/system_files/usr/bin/hearth-proton-run" "$root/bin/" && chmod 755 "$root/bin/hearth-proton-run"
if [ -f "$repo/os/system_files/usr/share/hearth/proton-rules.json" ]; then cp "$repo/os/system_files/usr/share/hearth/proton-rules.json" "$root/usr/share/hearth/"; fi

# --- the first sign-in to Steam is in Desktop Mode (nimbus-session reads this: steam_nobody_signed_in)
mkdir -p "$root/usr/share/nimbus"; echo "Nobody signed in to Steam yet: Desktop Mode first, where Steam's sign-in window opens (nimbus-session)" > "$root/usr/share/nimbus/steam-sign-in-first"

# --- where Steam comes from: the Hearth Store's Steam page, Mantel's card and nimbus-session go by this file (Debian hasn't got it)
mkdir -p "$root/usr/share/hearth"; printf 'version = %s\nsize = %s\n' "$(conf steam.version)" "$(conf steam.size)" > "$root/usr/share/hearth/steam-from-valve"

# --- hearth-steam (Rust), a static program like the start-up tools
cargo test -q --manifest-path "$here/games/tools/Cargo.toml" --target-dir "$out/target"
cargo build --release --manifest-path "$here/games/tools/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
cp "$out/target/x86_64-unknown-linux-musl/release/hearth-steam" "$root/bin/"
# (Debian's Steam writes a menu entry into the person's own folder that starts /usr/games/steam; after a move it has to start here too. That
# folder isn't in PATH, so nothing takes it for Steam being installed.)
mkdir -p "$root/usr/games"; ln -sfn /bin/hearth-steam "$root/usr/games/steam"

# --- the checks' own small programs (checks.d/40-games.sh): a 32-bit hello, and one that draws with Vulkan and looks at what it drew
t="$root/usr/share/hearth/checks.d/games"; mkdir -p "$t"
if [ -x "$sys/.i686/toolchain/bin/i686-hearth-linux-gnu-gcc" ]; then
  "$sys/.i686/toolchain/bin/i686-hearth-linux-gnu-gcc" --sysroot="$R32" -O2 -s -o "$t/hello32" "$here/games/tests/hello.c"
  "$sys/.i686/toolchain/bin/i686-hearth-linux-gnu-g++" --sysroot="$R32" -O2 -s -o "$t/hello32pp" "$here/games/tests/hello.cc"
  "$sys/.i686/toolchain/bin/i686-hearth-linux-gnu-gcc" --sysroot="$R32" -O2 -s -o "$t/vkdraw32" "$here/games/tests/vkdraw.c" -lvulkan
fi
"$out/bin/hearth-gcc" -O2 -s -o "$t/vkdraw64" "$here/games/tests/vkdraw.c" -lvulkan
for p in xnames xwin xshot xpicture; do "$out/bin/hearth-gcc" -O2 -s -o "$t/$p" "$here/games/tests/$p.c" -lX11; done
"$out/bin/hearth-gcc" -O2 -s -o "$t/xnosurface" "$here/games/tests/xnosurface.c" -lX11 -lwayland-client
echo "::notice title=Games::$pv $(du -sh "$pd" | cut -f1), gamescope $(du -h "$root/bin/gamescope" 2>/dev/null | cut -f1), hearth-steam $(du -h "$root/bin/hearth-steam" | cut -f1)"
