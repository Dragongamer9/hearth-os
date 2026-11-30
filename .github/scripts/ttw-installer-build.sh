#!/bin/bash
# Builds Hearth's TTW installer (the Mod Manager's Whole-game conversions: Tale of Two Wastelands) from
# SulfurNitride's ttw_linux_installer (GPL-3.0-only) at a pinned commit, inside the image's own base, as the rest of
# the Mod Manager is built. Only its command-line program (mpi_installer) is used; it ships next to hearth-mods in the
# Mod Manager's Store part as ttw-installer, with its licence and the source's address. Out: /out/ttw-installer.tar
set -eu
COMMIT=5271bfe7bff952404f1a106c0ac83419b56d7d9b   # v0.2.2, Nov 27, 2026
. "$(dirname "$0")/part-build-tools.sh"
part_tools libasound2-dev git make cmake g++
export HOME=/tmp/w CARGO_HOME=/tmp/w/cargo
mkdir -p /tmp/w/ttw && cd /tmp/w/ttw
git init -q && git remote add origin https://github.com/SulfurNitride/ttw_linux_installer
git fetch -q --depth 1 origin "$COMMIT" && git checkout -q FETCH_HEAD
if ! cargo build --release --locked --bin mpi_installer > /tmp/w/ttw-build.log 2>&1; then
  grep -A8 '^error' /tmp/w/ttw-build.log | head -40 | tr '\n' '|' | cut -c1-3500 | while read -r l; do echo "::error title=TTW installer build::$l"; done
  grep -q '^error' /tmp/w/ttw-build.log || echo "::error title=TTW installer build::$(tail -c 3000 /tmp/w/ttw-build.log | tr '\n' '|')"
  exit 1
fi
mkdir -p /tmp/w/ttw-out
install -m755 target/release/mpi_installer /tmp/w/ttw-out/ttw-installer
/tmp/w/ttw-out/ttw-installer --help >/dev/null
cp LICENSE /tmp/w/ttw-out/ttw-installer.LICENSE
printf 'ttw-installer: SulfurNitride/ttw_linux_installer (GPL-3.0-only), source https://github.com/SulfurNitride/ttw_linux_installer at %s\n' "$COMMIT" > /tmp/w/ttw-out/ttw-installer.SOURCE
tar -C /tmp/w/ttw-out -cf /out/ttw-installer.tar .
echo "::notice title=TTW installer::built at $COMMIT ($(du -h /tmp/w/ttw-out/ttw-installer | cut -f1))"
