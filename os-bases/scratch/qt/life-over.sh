#!/usr/bin/env bash
# What changed here since a system was built, put over it, so a fix is tried without building everything again (scratch-everyday.yml).
#   life-over.sh make FROM OVER     everything that changed since commit FROM, into the folder OVER (Hearth Settings is built when it changed)
#   life-over.sh put OUT OVER       into OUT/root, with what this branch's recipes add
set -euo pipefail
repo="$(cd "$(dirname "$0")/../../.." && pwd)"; s="$repo/os-bases/scratch"
if [ "$1" = make ]; then
  mkdir -p "$3"; over="$(realpath "$3")"; cd "$repo"; git fetch -q --depth=1 origin "$2"
  changed="$(git diff --name-only --diff-filter=d "$2" HEAD)"
  while read -r f; do
    case "$f" in
      hosts/linux/desktop/shell/*|hosts/linux/desktop/theme/*|hosts/linux/desktop/labwc/*|hosts/linux/desktop/open.sh) to="usr/share/nimbus/desktop/${f#hosts/linux/desktop/}" ;;
      hosts/linux/session/nimbus-*) to="bin/$(basename "$f")" ;;
      os/system_files/usr/bin/*) to="bin/$(basename "$f")" ;;
      os/system_files/usr/*) to="${f#os/system_files/}" ;;
      *) continue ;;
    esac
    mkdir -p "$over/$(dirname "$to")"; cp "$f" "$over/$to"; if head -c2 "$f" | grep -q '^#!'; then chmod 755 "$over/$to"; fi; echo "$to"
  done <<< "$changed"
  sudo apt-get update -qq
  if grep -q '^os-bases/scratch/init/' <<< "$changed"; then
    m=os-bases/scratch/init/Cargo.toml; sudo apt-get install -yqq musl-tools >/dev/null; rustup target add x86_64-unknown-linux-musl
    cargo test -q --manifest-path $m --target-dir target; cargo build -q --release --manifest-path $m --target x86_64-unknown-linux-musl --target-dir target
    # (only the ones that changed: PID 1 and the rest stay as they were built)
    mkdir -p "$over/bin"; for b in hearth-session hearth-people hearth-ctl hearth-login hearth-crash; do install -m755 "target/x86_64-unknown-linux-musl/release/$b" "$over/bin/"; echo "bin/$b"; done
  fi
  if grep -q '^hosts/hearth-tools/' <<< "$changed"; then
    sudo apt-get install -yqq libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libsoup-3.0-dev >/dev/null
    (cd hosts/hearth-tools && cargo test --target-dir "$repo/target-tools" logs && cargo build --release --target-dir "$repo/target-tools" --bin hearth-tools)
    mkdir -p "$over/bin"; install -m755 target-tools/release/hearth-tools "$over/bin/"; echo bin/hearth-tools
  fi
  if grep -qE '^hosts/hearth-ui/(src|apps/settings)/' <<< "$changed"; then
    sudo apt-get install -yqq libxkbcommon-dev libwayland-dev libdbus-1-dev pkg-config >/dev/null
    cargo test --manifest-path hosts/hearth-ui/Cargo.toml -p hearth-settings-app --target-dir target-ui
    cargo build --release --manifest-path hosts/hearth-ui/Cargo.toml -p hearth-settings-app --target-dir target-ui
    mkdir -p "$over/usr/libexec/hearth/apps"; install -m755 target-ui/release/hearth-settings-app "$over/usr/libexec/hearth/apps/"
  fi
else
  out="$2"; root="$out/root"; [ -d "$3" ] && sudo cp -a --no-preserve=ownership "$3/." "$root/"
  sudo mkdir -p "$root/usr/lib/sysctl.d"; sudo install -m644 "$s/devices/sysctl.conf" "$root/usr/lib/sysctl.d/50-hearth.conf"   # (parts.d/60-devices.sh)
  sudo grep -rlIE '^#!' "$root/usr/libexec/nimbus" "$root/usr/libexec/hearth" | sudo xargs -r chmod 755   # (as parts.d/10-qt.sh)
  # (the recipe's own lines, so what's tried is what gets built)
  sudo bash -c "$(sed -n '/KIND-BEGIN/,/KIND-END/p' "$s/recipes/build.d/qt-xdgutils.sh")
grep -q 'kind=.*gio info' '$root/bin/xdg-mime' || kind_from_gio '$root/bin/xdg-mime'"
  [ -e "$root/usr/libexec/gio-launch-desktop" ] || { g="$(sudo find "$out/sysroot/usr" -name gio-launch-desktop | head -1)"; echo "GLib's launcher: ${g:-not built}"; strings -a "$root"/usr/lib/libgio-2.0.so.0 | grep gio-launch-desktop; sudo install -m755 "$g" "$root/usr/libexec/gio-launch-desktop"; }
  grep -c 'gio info -a standard::content-type "$1" 2>/dev/null | sed' "$root/bin/xdg-mime"; ls -la "$root/usr/libexec/gio-launch-desktop"
fi
