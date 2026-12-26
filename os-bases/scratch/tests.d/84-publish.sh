#!/usr/bin/env bash
# A dry run of publishing (.github/workflows/scratch-publish.yml): this build's system and start program are made ready for the Hearth Store by
# the same script, with names and addresses as a real release's; put into the Store's real list of today, signed with a key made here; and a
# PC with the build before it updates from them as if they were published, starts them, and goes back. Nothing leaves this machine.   84-publish.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-web.sh"
test_system
web="$w/dry" at=/Dragongamer9/hearth-os/releases/download; rm -rf "${web:?}"; mkdir -p "$web/store" "$web/files"
repo="$here/../.."; (cd "$repo" && git fetch -q --depth=1 origin store && git show FETCH_HEAD:catalog.json) > "$web/store/catalog.json" || fail "the Store's list of today"
was="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["apps"]), d["serial"])' "$web/store/catalog.json")"
for x in system hearth-boot; do
  TMP_AT="$w" COMP=zstd PIECE_MB=900 "$here/publish/make.sh" $x dry-2 "$out" "https://github.com$at/scratch-$x-dry-2" "$web/files/scratch-$x-dry-2" "$web/store/catalog.json" "A dry run|Of $x" || fail "making $x ready"; done
python3 - "$web/store/catalog.json" $was <<'P' || fail "the list isn't today's with two things more"
import json, sys
d = json.load(open(sys.argv[1])); assert len(d['apps']) == int(sys.argv[2]) and d['serial'] == int(sys.argv[3]) + 2
assert [s['version'] for s in d['systems'] if s['os'] == 'scratch'] == ['dry-2'] and [l['version'] for l in d['layers'] if l['id'] == 'hearth-boot'] == ['dry-2']
P
# signed as the website's workflow does it
openssl pkeyutl -sign -inkey "$w/key.pem" -rawin -in "$web/store/catalog.json" -out "$w/dry.sig"; od -An -v -tx1 "$w/dry.sig" | tr -d ' \n' > "$web/store/catalog.json.sig"
echo "{\"$at/\": \"https://release-assets.githubusercontent.com/files/\"}" > "$web/moved.json"
web_up "$web" hearthos.fun github.com release-assets.githubusercontent.com
SYSTEM="$w/system.sqfs" SYSTEM_VERSION=dry-1 DATA_MIB=4096 "$here/disk.sh" "$out" "$w/dry.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
mtype -i "$w/dry.img@@1M" ::/hearth/b/cmdline | tr -d '\n' > "$w/line"; echo ' hearth.test.run=/dev/vdb loglevel=4' >> "$w/line"; mcopy -o -i "$w/dry.img@@1M" "$w/line" ::/hearth/b/cmdline
steps dry "$w/ca.pem" < <(cat <<'S'
n="$(cat /data/system/step 2>/dev/null || echo 0)"; export CURL_CA_BUNDLE=/run/test/ca.pem; next() { echo $((n + 1)) > /data/system/step; sync; exit 10; }
wrong() { echo "NOT RIGHT at step $n: $*"; exit 1; }; is() { hearth-update status --json | jq -r "$1"; }
echo "STEP $n"; hearth-update status; v="$(cat /boot/efi/hearth/$(is .running.slot)/version)"
case "$n" in
  0) [ "$v" = dry-1 ] || wrong "this is $v"; grep -q hearthos.fun /etc/hosts || echo '10.0.2.2 hearthos.fun github.com release-assets.githubusercontent.com' >> /etc/hosts
     hearth-update updates | tail -1 > /run/up; cat /run/up; [ "$(jq -r 'map(select(.newer) | .id) | sort | join(" ")' /run/up)" = "hearth-boot system" ] || wrong "what the Store has"
     echo mine > /home/hearth/Documents/mine; hearth-update install hearth-boot || exit 1; next ;;
  1) grep -q 'hearth.loader=' /proc/cmdline; hearth-update updates | tail -1 | jq -e 'map(select(.id == "hearth-boot"))[0].newer | not' || wrong "the start program isn't the new one"; hearth-update install system || exit 1; next ;;
  2) [ "$v" = dry-2 ] && [ "$(cat /home/hearth/Documents/mine)" = mine ] || wrong "this is $v"; echo RUNS-WHAT-WAS-MADE-READY; hearth-update back || exit 1; next ;;
  3) [ "$v" = dry-1 ] || wrong "this is $v"; echo AND-BACK ;;
esac
S
)
SECONDS_MOST=2400 "$here/run-disk.sh" "$w/dry.img" "$w/dry-run" "$w/dry.steps" || { sort "$w/web.log" | uniq -c | tail -20; fail "updating from what was made ready"; }
has dry-run RUNS-WHAT-WAS-MADE-READY; has dry-run AND-BACK
grep -q "^$at/scratch-system-dry-2/.* sent-on" "$w/web.log" || fail "the files didn't come from a release's address"
rm -rf "${w:?}/dry.img" "${web:?}" "${w:?}"/*.steps
echo "this build's system and start program, made ready as scratch-publish.yml does and put into the Store's list of today ($was: apps, number): a PC with the one before updates from it, runs it, and goes back; nothing was published"
