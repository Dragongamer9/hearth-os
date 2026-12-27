#!/bin/sh
# Games: what Steam, Proton and Game Mode stand on, in the started system. Drawing on a graphics card is tests.d/40-games.sh
# (there's no Vulkan driver for a virtual PC's screen in here).
[ "$(ulimit -Hn)" -ge 524288 ] 2>/dev/null || { echo "wrong: a program may only open $(ulimit -Hn) files"; early=1; }
t=/usr/share/hearth/checks.d/games; bad=${early:-0}
no() { echo "wrong: $*"; bad=1; }
me() { chroot --userspec=1000:1000 --groups=1000,29,44,104 / /usr/bin/env HOME=/home/hearth USER=hearth LANG=en_US.UTF-8 "$@"; }
# 32-bit programs, C and C++
o="$($t/hello32 2>&1)" && echo "$o" || no "a 32-bit C program: $o"
o="$($t/hello32pp 2>&1)" && echo "$o" || no "a 32-bit C++ program: $o"
# ldd knows both kinds (Steam asks it which libraries are missing)
for p in $t/hello32 /bin/bash; do o="$(ldd $p 2>&1)"; case "$o" in *"not found"*) no "ldd $p: $o" ;; *"libc.so.6 => /"*) echo "ldd reads $p" ;; *) no "ldd $p: $o" ;; esac; done
# a real bash, as Valve's scripts expect
o="$(/bin/bash -c 'declare -A a=([x]=y); shopt -s extglob; [[ abc == @(abc|d) ]] && printf "%s %s\n" "${a[x]}" "${BASH_VERSINFO[0]}"' 2>&1)"
case "$o" in "y 5") echo "bash is GNU's, version 5" ;; *) no "/bin/bash: $o" ;; esac
# both sets of libraries are listed, OpenGL and Vulkan in each
l="$(/sbin/ldconfig -p 2>&1)"
for n in libGL.so.1 libEGL.so.1 libvulkan.so.1 libGLX_mesa.so.0 libEGL_mesa.so.0 libX11.so.6 libxcb.so.1 libwayland-client.so.0 libasound.so.2; do
  for d in /usr/lib/ /usr/lib32/; do case "$l" in *"=> $d$n"*) ;; *) no "$n isn't listed in $d" ;; esac; done
done
# what Valve's own list for Steam asks of a system (steam-libs-amd64 and -i386 in its launcher), and what it recommends. Not here:
# NSS (64-bit; Steam brings its own) and NetworkManager's library for 32-bit programs.
for n in libc.so.6 libcrypt.so.1 libEGL.so.1 libgbm.so.1 libGL.so.1 libgcc_s.so.1 libgpg-error.so.0 libstdc++.so.6 libudev.so.1 libxcb-dri3.so.0 libxcb.so.1 libXinerama.so.1 libX11.so.6 \
  libfontconfig.so.1 libfreetype.so.6 libxkbcommon-x11.so.0 libva.so.2 libva-drm.so.2 libva-x11.so.2 libXss.so.1 libdbus-1.so.3 libpulse.so.0; do
  for d in /usr/lib/ /usr/lib32/; do case "$l" in *"=> $d$n"*) ;; *) no "Steam asks for $n, which isn't in $d" ;; esac; done
done
# and what Proton's own 32-bit parts are linked to when it's started without Steam
for n in libgnutls.so.30 libusb-1.0.so.0 libvdpau.so.1; do case "$l" in *"=> /usr/lib32/$n"*) ;; *) no "Proton asks for $n, which isn't in /usr/lib32" ;; esac; done
# Vulkan's loader and every driver open, 64-bit and 32-bit (2: no card for them here, which is right in a virtual PC)
for b in 64 32; do o="$($t/vkdraw$b 2>&1)"; c=$?; echo "$o"; [ $c = 0 ] || [ $c = 2 ] || no "vkdraw$b ended with $c"; done
ls /usr/share/vulkan/icd.d/*x86_64* >/dev/null 2>&1 && ls /usr/share/vulkan/icd.d/*i686* >/dev/null 2>&1 || no "Vulkan's driver lists aren't both there"
for j in /usr/share/vulkan/icd.d/*.json; do f="$(sed -n 's/.*"library_path": *"\([^"]*\)".*/\1/p' "$j" 2>/dev/null)"; [ -z "$f" ] || [ -e "$f" ] || no "$j names $f, which isn't there"; done
# the box Steam's games run in, as the person, without any right of root's
o="$(me /usr/bin/bwrap --unshare-all --uid 0 --ro-bind / / --proc /proc --dev /dev --tmpfs /tmp /bin/id -u 2>&1)"; [ "$o" = 0 ] && echo "bubblewrap: a box of its own, as you" || no "bubblewrap as you: $o"
# gamescope starts (its version), Steam's helper says what's there
o="$(me /usr/bin/gamescope --version 2>&1)" && echo "gamescope: $(echo "$o" | tail -1)" || no "gamescope: $o"
[ "$(readlink /usr/games/steam)" = /bin/hearth-steam ] || no "/usr/games/steam, which the menu entry of Debian's Steam starts, isn't here"
o="$(me /bin/hearth-steam check 2>&1)" && echo "$o" || no "hearth-steam check: $o"
# what nimbus-session and nimbus-mode call to go into Game Mode and out of it
for p in setsid timeout pgrep pkill ps sed tail tr wc cut readlink dirname find nm-online python3; do command -v $p >/dev/null 2>&1 || no "Game Mode needs $p, which isn't here"; done
# Steam's place in the Hearth Store, the overlay and GameMode (64 and 32-bit), Decky Loader with Hearth's plugins
grep -q '^version = [0-9]' /usr/share/hearth/steam-from-valve || no "the Hearth Store isn't told where Steam comes from"
for f in /bin/mangoapp /bin/gamemoded /usr/lib/mangohud/libMangoHud.so /usr/lib/mangohud/libMangoHud_opengl.so /usr/lib/mangohud/libMangoHud_shim.so /usr/lib32/mangohud/libMangoHud.so /usr/lib32/mangohud/libMangoHud_opengl.so /usr/lib32/libgamemode.so.0 /usr/lib/libgamemode.so.0; do
  [ -e $f ] || { no "$f isn't here"; continue; }; o="$(ldd $f 2>&1)"; case "$o" in *"not found"*) no "$f: $(echo "$o" | grep 'not found')" ;; esac
done
n="$(ls /usr/share/vulkan/implicit_layer.d/MangoHud*.json | wc -l)"; [ "$n" = 2 ] || no "MangoHud is listed for Vulkan $n times, not for 64 and 32-bit"
[ "$(head -c 4 /usr/lib/hearth-decky/PluginLoader | od -An -tx1 | tr -d ' \n')" = 7f454c46 ] && [ "$(sha256sum < /usr/lib/hearth-decky/PluginLoader | cut -d' ' -f1)" = "$(cat /usr/share/hearth/checks.d/games/decky.sha256)" ] || no "Decky Loader isn't as it was released"
for p in sync link music; do [ -s /usr/share/hearth/decky-hearth-$p/dist/index.js ] || no "Hearth's $p plugin isn't here"; done
systemctl is-active -q hearth-decky@hearth.service && no "Decky Loader runs without Game Mode"
o="$(me /bin/hearth-library --list-games 2>&1 | tail -1)"; case "$o" in "["*) echo "Hearth's list of games: $o" | cut -c1-200 ;; *) no "hearth-library: $o" ;; esac
[ -e /home/hearth/.local/share/Steam ] && no "Steam is here without anyone getting it"
exit $bad
