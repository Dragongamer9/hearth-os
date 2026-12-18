#!/bin/bash
# CI only (gamescope-hearth.yml): builds Hearth's gamescope (gamescope-hearth-build.sh), then runs it headless with
# software Vulkan next to Debian's own, with and without a lease asked for. There's no DRM here, so the headless
# backend never leases: this proves the patched program starts and runs its app wherever Debian's does.
#   gamescope-hearth-headless.sh <repo root> <out folder>
set -uo pipefail
bash "$1/.github/scripts/gamescope-hearth-build.sh" "$1" "$2" || exit 1
out="$2"
apt-get install -y -qq mesa-vulkan-drivers xwayland >/dev/null 2>&1
apt-get install -y -qq -t trixie-backports gamescope >/dev/null 2>&1
useradd -m t; mkdir -p /tmp/r && chown t /tmp/r && chmod 700 /tmp/r
gs_run() {
  runuser -u t -- env XDG_RUNTIME_DIR=/tmp/r HEARTH_GAMESCOPE_LEASE="$2" HEARTH_GAMESCOPE_LEASE_CMD="$out/hearth-cooler-kms" \
    timeout 40 "$1" --backend headless -W 640 -H 480 -- sh -c "echo inner-ran" > /tmp/run.log 2>&1
  grep -q inner-ran /tmp/run.log
}
stock=$(command -v gamescope || ls /usr/games/gamescope 2>/dev/null)
if [ -z "$stock" ] || ! gs_run "$stock" ""; then
  echo "::warning title=headless::Debian's own gamescope doesn't run headless here either: $(tail -4 /tmp/run.log 2>/dev/null | tr '\n' ' ' | cut -c1-500)"
else
  for lease in "" "DP-3"; do
    if gs_run "$out/gamescope" "$lease"; then echo "::notice title=headless (lease=${lease:-none})::Hearth's gamescope ran its app, like Debian's"
    else echo "::error title=headless (lease=${lease:-none})::$(tail -8 /tmp/run.log | tr '\n' ' ' | cut -c1-900)"; exit 1; fi
  done
fi
ls -la "$out"
