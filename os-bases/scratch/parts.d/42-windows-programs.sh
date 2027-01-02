# Finished parts of others that Windows programs on our own layer (exe/README.md) use, unchanged, each with its license beside it:
# FAudio (XAudio2's mixing), built here from its source; DXVK and vkd3d-proton (Direct3D on Vulkan), the ones in the built-in Proton
# (40-games.sh), shown here by links, so they're in the system once. Sourced by build.sh. Nothing of the C groundwork changes.
wp="$root/usr/share/brackhorn/windows"; rm -rf "$wp"; mkdir -p "$wp/32" "$out/downloads"
wp_get() { # url sha256 file
  [ "$(sha256sum "$out/downloads/$3" 2>/dev/null | cut -d' ' -f1)" = "$2" ] || curl -fsSL --retry 5 --retry-all-errors -o "$out/downloads/$3" "$1"
  echo "$2  $out/downloads/$3" | sha256sum -c - >/dev/null || { echo "error: $3 isn't what was recorded"; exit 1; }
}

# --- FAudio: kept between runs of the build machine's copy for as long as its source and how it's built stay the same
read -r _ wp_v wp_url wp_sha < <(grep '^faudio ' "$here/sources/more.list")
wp_get "$wp_url" "$wp_sha" "faudio-$wp_v.tar.gz"
wp_mark="$(cat "$here/exe/others/faudio.sh" <(echo "$wp_sha") | sha256sum | cut -c1-16)"
if [ ! -f "$out/windows-parts/$wp_mark/FAudio32.dll" ]; then
  rm -rf "$out/windows-parts"; bash "$here/exe/others/faudio.sh" "$out/windows-parts/new" "$out/downloads/faudio-$wp_v.tar.gz"
  mv "$out/windows-parts/new" "$out/windows-parts/$wp_mark"
fi
install -m644 "$out/windows-parts/$wp_mark"/* "$wp/"

# --- DXVK and vkd3d-proton out of the built-in Proton, for 64 and for 32 bit programs (those in 32/, since they have the same names)
wp_p="$(sed -n 's/^proton.version = //p' "$here/games/versions.conf")"; wp_wine="usr/share/hearth/proton/$wp_p/files/lib/wine"
for wp_k in dxvk vkd3d-proton; do
  for wp_a in x86_64-windows: i386-windows:32/; do
    wp_n=0; for wp_f in "$root/$wp_wine/$wp_k/${wp_a%%:*}"/*.dll; do
      [ -f "$wp_f" ] || continue
      wp_to="${wp_a#*:}"; ln -s "${wp_to:+../}../../hearth/proton/$wp_p/files/lib/wine/$wp_k/${wp_a%%:*}/$(basename "$wp_f")" "$wp/$wp_to$(basename "$wp_f")"; wp_n=$((wp_n + 1)); done
    [ "$wp_n" -ge 2 ] || { echo "error: the built-in Proton has no $wp_k in $wp_wine/$wp_k/${wp_a%%:*}: $(ls "$root/$wp_wine" "$root/$wp_wine/$wp_k" 2>&1 | tr '\n' ' ')"; exit 1; }
  done
done
wp_get https://raw.githubusercontent.com/doitsujin/dxvk/v2.5.3/LICENSE a5cb1a6ded7d2d7e92d550ba28edd21be2d1d4044662b399887351023e30ce64 dxvk-license
wp_get https://raw.githubusercontent.com/HansKristian-Work/vkd3d-proton/v2.14.1/LICENSE dc626520dcd53a22f727af3ee42c770e56c97a64fe3adb063799d8ab032fe551 vkd3d-proton-license
install -m644 "$out/downloads/dxvk-license" "$wp/DXVK-LICENSE.txt"; install -m644 "$out/downloads/vkd3d-proton-license" "$wp/vkd3d-proton-LICENSE.txt"
for wp_f in "$wp"/*.dll "$wp"/32/*.dll; do [ "$(head -c 2 "$wp_f")" = MZ ] || { echo "error: $wp_f leads nowhere"; exit 1; }; done
echo "::notice title=Windows programs' parts::$(du -sk "$wp" | cut -f1) KB: $(cd "$wp" && echo *.dll 32/*.dll)"
