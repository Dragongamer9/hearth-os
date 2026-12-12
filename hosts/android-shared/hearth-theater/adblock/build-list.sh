#!/usr/bin/env bash
# Theater's ad and tracker list (AdBlock.kt), for Hearth TV and Hearth Truck: Hearth's own list of the ad networks
# behind scam overlays (curated.txt, always there), plus two free public lists of ad servers (Peter Lowe's, free to
# use; anudeepND/blacklist's adservers, MIT) when they can be fetched. Usage: build-list.sh <out file> <app name>
set -euo pipefail
out="$1"; who="${2:-Hearth}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$(dirname "$out")"
{
  grep -v '^#' "$here/curated.txt"
  curl -fsSL --max-time 60 'https://pgl.yoyo.org/adservers/serverlist.php?hostformat=nohtml&showintro=0&mimetype=plaintext' || echo "::warning title=Ad list::Peter Lowe's list couldn't be fetched" >&2
  curl -fsSL --max-time 60 https://raw.githubusercontent.com/anudeepND/blacklist/master/adservers.txt | awk '!/^#/ {print $2}' || echo "::warning title=Ad list::anudeepND's list couldn't be fetched" >&2
} | tr 'A-Z' 'a-z' | tr -d '\r' | grep -E '^[a-z0-9_-]+(\.[a-z0-9_-]+)*\.[a-z]{2,}$' | sort -u > /tmp/ads.txt
{ echo "# $who's ad and tracker list, built $(date -u +%F): Hearth's own (hosts/android-shared/hearth-theater/adblock/curated.txt), Peter Lowe's ad servers (pgl.yoyo.org) and anudeepND/blacklist (MIT)"; cat /tmp/ads.txt; } > "$out"
n=$(wc -l < /tmp/ads.txt)
[ "$n" -ge 50 ] || { echo "::error title=Ad list::only $n domains"; exit 1; }
echo "::notice title=Ad list::$n ad and tracker domains in the APK ($(du -h "$out" | cut -f1))"
