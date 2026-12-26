# Games: MangoHud with mangoapp (nimbus-session starts gamescope with --mangoapp when it's there: Steam's performance overlay in
# Game Mode), and GameMode. 64-bit and 32-bit, from recipes/list.d/52-games-overlay.list. Sourced by build.sh.
# (after 50-apps.sh, which has the message bus's services and strips everything before it)
R32="$sys/.i686/sysroot"; strip64="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"; strip32="$sys/.i686/toolchain/bin/i686-hearth-linux-gnu-strip"
for b in mangohud mangoapp mangohudctl gamemoded gamemoderun gamemodelist gamemode-simulate-game; do
  if [ -e "$sys/usr/bin/$b" ]; then cp -a "$sys/usr/bin/$b" "$root/bin/$b"; "$strip64" "$root/bin/$b" 2>/dev/null || true; fi
done
for b in mangohud mangoapp gamemoded gamemoderun; do [ -x "$root/bin/$b" ] || { echo "error: $b wasn't built"; exit 1; }; done
rm -rf "$root/usr/lib/mangohud" "$root/usr/lib32/mangohud"
cp -a "$sys/usr/lib/mangohud" "$root/usr/lib/"; cp -a "$R32/usr/lib32/mangohud" "$root/usr/lib32/"
find "$root/usr/lib/mangohud" -name '*.so*' -type f -exec "$strip64" --strip-unneeded {} +
find "$root/usr/lib32/mangohud" -name '*.so*' -type f -exec "$strip32" --strip-unneeded {} +
for l in libglfw.so libgamemode.so libgamemodeauto.so; do cp -a "$sys"/usr/lib/$l* "$root/usr/lib/"; done
# How Vulkan finds it: on for a program only when MANGOHUD=1 is set for it. The 32-bit list beside the 64-bit one.
mkdir -p "$root/usr/share/vulkan/implicit_layer.d"
cp "$sys"/usr/share/vulkan/implicit_layer.d/MangoHud*.json "$R32"/usr/share/vulkan/implicit_layer.d/MangoHud*.json "$root/usr/share/vulkan/implicit_layer.d/"
for j in "$root"/usr/share/vulkan/implicit_layer.d/MangoHud*.json; do if grep -qF "$sys" "$j"; then echo "error: $j names the build machine's folder"; exit 1; fi; done
# GameMode: started by your message bus when a game asks; the few things it does as root (the processor's speed) go through polkit.
mkdir -p "$root/usr/share/dbus-1/services" "$root/usr/libexec/gamemode" "$root/usr/share/polkit-1/actions" "$root/usr/share/polkit-1/rules.d"
cp "$sys/usr/share/dbus-1/services/com.feralinteractive.GameMode.service" "$root/usr/share/dbus-1/services/"
cp -a "$sys"/usr/libexec/gamemode/. "$root/usr/libexec/gamemode/"
cp "$sys"/usr/share/polkit-1/actions/com.feralinteractive.GameMode.policy "$root/usr/share/polkit-1/actions/"
if [ -f "$sys/usr/share/polkit-1/rules.d/gamemode.rules" ]; then cp "$sys/usr/share/polkit-1/rules.d/gamemode.rules" "$root/usr/share/polkit-1/rules.d/"; fi
for f in "$root/usr/share/dbus-1/services/com.feralinteractive.GameMode.service" "$root/usr/share/polkit-1/actions/com.feralinteractive.GameMode.policy"; do if grep -qF "$out" "$f"; then echo "error: $f names the build machine's folder"; exit 1; fi; done
# Their licenses (MIT, BSD-3-Clause, zlib).
for n in mangohud:MangoHud-v0.8.2-Source/LICENSE gamemode:gamemode-1.8.2/LICENSE.txt glfw:3.4/LICENSE.md; do
  f="$out/src/${n#*:}"; d="$sys/usr/share/licenses/${n%%:*}"
  if [ -f "$f" ]; then mkdir -p "$d" && cp "$f" "$d/"; fi   # (kept with the built parts: the source isn't there the next time)
  [ -d "$d" ] || { echo "error: ${n%%:*}'s license isn't in $f"; exit 1; }
  mkdir -p "$root/usr/share/licenses" && cp -a "$d" "$root/usr/share/licenses/"
done
echo "::notice title=Overlay and GameMode::MangoHud $("$root/bin/mangohud" --version 2>/dev/null | tail -1), $(du -ch "$root/usr/lib/mangohud" "$root/usr/lib32/mangohud" "$root/bin/mangoapp" | tail -1 | cut -f1); lists: $(ls "$root/usr/share/vulkan/implicit_layer.d" | tr '\n' ' ')"
