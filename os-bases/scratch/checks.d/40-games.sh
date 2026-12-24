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
# Vulkan's loader and every driver open, 64-bit and 32-bit (2: no card for them here, which is right in a virtual PC)
for b in 64 32; do o="$($t/vkdraw$b 2>&1)"; c=$?; echo "$o"; [ $c = 0 ] || [ $c = 2 ] || no "vkdraw$b ended with $c"; done
ls /usr/share/vulkan/icd.d/*x86_64* >/dev/null 2>&1 && ls /usr/share/vulkan/icd.d/*i686* >/dev/null 2>&1 || no "Vulkan's driver lists aren't both there"
for j in /usr/share/vulkan/icd.d/*.json; do f="$(sed -n 's/.*"library_path": *"\([^"]*\)".*/\1/p' "$j" 2>/dev/null)"; [ -z "$f" ] || [ -e "$f" ] || no "$j names $f, which isn't there"; done
# the box Steam's games run in, as the person, without any right of root's
o="$(me /usr/bin/bwrap --unshare-all --uid 0 --ro-bind / / --proc /proc --dev /dev --tmpfs /tmp /bin/id -u 2>&1)"; [ "$o" = 0 ] && echo "bubblewrap: a box of its own, as you" || no "bubblewrap as you: $o"
# gamescope starts (its version), Steam's helper says what's there
o="$(me /usr/bin/gamescope --version 2>&1)" && echo "gamescope: $(echo "$o" | tail -1)" || no "gamescope: $o"
o="$(me /bin/hearth-steam check 2>&1)" && echo "$o" || no "hearth-steam check: $o"
# what nimbus-session and nimbus-mode call to go into Game Mode and out of it
for p in setsid timeout pgrep pkill ps sed tail tr wc cut readlink dirname find nm-online python3; do command -v $p >/dev/null 2>&1 || no "Game Mode needs $p, which isn't here"; done
[ -e /home/hearth/.local/share/Steam ] && no "Steam is here without anyone getting it"
exit $bad
