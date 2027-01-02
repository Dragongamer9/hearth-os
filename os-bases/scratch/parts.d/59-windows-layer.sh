# brackhorn-exe (exe/README.md): our own way to run Windows programs, in Rust, on Hearth's glibc and nothing else. The windows people see of it are the
# desktop's (brackhorn-programs, 54-brackhorn-desktop.sh), which starts each program in a box of its own; what that box needs has been in the system all along
# (40-games: bwrap; 20-services: curl; 50-apps: the rest), and this sees that it still is. Others' finished parts: 42-windows-programs.sh. Nothing that starts
# the PC or the session asks for any of it. Sourced by build.sh.
cbuild "$here/exe/Cargo.toml" > "$out/brackhorn-exe.log" 2>&1 \
  || { echo "error: brackhorn-exe didn't build:"; { grep -A14 -E '^error' "$out/brackhorn-exe.log" || tail -30 "$out/brackhorn-exe.log"; } | head -60; exit 1; }
install -m755 "$out/target-c/$CT/release/brackhorn-exe" "$root/bin/brackhorn-exe"
"$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/bin/brackhorn-exe"
wl_miss="$(readelf -d "$root/bin/brackhorn-exe" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | while read -r l; do [ -e "$root/usr/lib/$l" ] || printf '%s ' "$l"; done)"
for b in bwrap curl xdg-dbus-proxy notify-send update-mime-database update-desktop-database; do [ -x "$root/bin/$b" ] || wl_miss+="$b "; done
[ -z "$wl_miss" ] || { echo "error: what Windows programs need isn't in the system: $wl_miss"; exit 1; }
echo "::notice title=Windows programs::brackhorn-exe, $(du -k "$root/bin/brackhorn-exe" | cut -f1) KB"
