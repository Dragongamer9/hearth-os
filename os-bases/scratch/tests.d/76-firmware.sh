#!/usr/bin/env bash
# Firmware updates (fwupd) in a virtual PC with an NVMe drive.   76-firmware.sh OUT
#  1. It's found with its version, and Settings' helper gets its answers (checks.d/75-firmware.sh).
#  2. An update is really put in, the way Settings does it: fwupd's own pretend webcam (its test plugin, only turned on in here) and a
#     file made here for it. Nothing about it is sent anywhere: a pretend server listens where reports would go.
#  3. The power goes in the middle of one: the PC starts as before, the history says it was cut off, and it can be put in again.
# No real part's firmware is ever written.
. "$(dirname "$0")/../install/vm.sh"
sudo apt-get install -y -qq gcab >/dev/null
test_system
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/fw.img" 'good=a' empty 'hearth.test.run=/dev/vdb loglevel=4'
truncate -s 1G "$w/fw-drive.img"
# The updates: 1.2.4 and 1.2.5 for the pretend webcam (it reads its new version off the file).
mkdir -p "$w/cab"; for v in 4 5; do
  (cd "$w/cab" && printf '0x102000%s' $v > firmware.bin && cat > firmware.metainfo.xml <<X && gcab -c "pretend-$v.cab" firmware.bin firmware.metainfo.xml)
<?xml version="1.0" encoding="UTF-8"?>
<component type="firmware">
  <id>fun.hearth.pretend</id><name>Pretend webcam</name><summary>Firmware for a webcam that isn't there</summary>
  <description><p>For Hearth's own test.</p></description>
  <provides><firmware type="flashed">b585990a-003e-5270-89d5-3705a17f9a43</firmware></provides>
  <metadata_license>CC0-1.0</metadata_license><project_license>CC0-1.0</project_license><developer_name>ACME</developer_name>
  <releases><release urgency="high" version="1.2.$v" date="2026-12-2$v"><checksum filename="firmware.bin" target="content"/><description><p>Only a test.</p></description></release></releases>
  <custom><value key="LVFS::VersionFormat">triplet</value><value key="LVFS::UpdateProtocol">com.acme.test</value></custom>
</component>
X
done
steps fw "$here/checks.d/75-firmware.sh" "$w/cab" <<'S'
for _ in $(seq 60); do [ -S /run/dbus/system_bus_socket ] && break; sleep 0.5; done; sleep 5
n="$(cat /data/system/step 2>/dev/null || echo 0)"; echo $((n + 1)) > /data/system/step; sync
no() { echo "76-firmware: WRONG: $*"; tail -5 /tmp/upd /run/log/dbus.log 2>/dev/null; exit 1; }
H=/usr/share/nimbus/desktop/shell/hearth-firmware
ask() { python3 $H $1 2>&1 | tail -1 | python3 -c "import json,sys; d=json.load(sys.stdin); print(($2))"; }
webcam="next((x for x in d['devices'] if 'Webcam' in x['name']), {})"
pretend() { # DELAY in ms: the pretend webcam, how long writing to it takes, and where its updates come from
  for p in $(pgrep -x fwupd); do kill $p; done; for _ in $(seq 40); do up || break; sleep 0.5; done
  printf '[fwupd]\nIdleTimeout=600\nEspLocation=/boot/efi\nTestDevices=true\nOnlyTrusted=false\n[test]\nWriteSupported=true\nWriteDelay=%s\n' "$1" > /etc/fwupd/fwupd.conf
  mkdir -p /tmp/cabs; cp /run/test/cab/pretend-$2.cab /tmp/cabs/
  printf '[fwupd Remote]\nEnabled=true\nTitle=Pretend\nMetadataURI=file:///tmp/cabs\nReportURI=http://127.0.0.1:8099/report\nAutomaticReports=false\nApprovalRequired=false\n' > /etc/fwupd/remotes.d/pretend.conf
}
up() { local p; for p in $(pgrep -x fwupd); do grep -qs "^State:.Z" /proc/$p/status || return 0; done; return 1; }   # (ended ones stay in the list here)
update() { PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-admin firmware-update "$1" > /tmp/upd 2>&1; }
# While PID 1 waits for this file it starts no service that comes after another one: logind and polkit, the way their services have them.
there() { busctl --system --acquired --no-legend list 2>/tmp/bus.err | grep -q "^$1 "; }
bring() { # SERVICE BUS-NAME
  there "$2" && return; local r; r="$(sed -n 's/^run = //p' "/etc/hearth/services/$1.service")"; [ -n "$r" ] || no "$1's service says no program"
  ${r% --no-debug} > "/tmp/$1.said" 2>&1 & local p=$!
  for _ in $(seq 60); do there "$2" && return; sleep 0.25; done
  no "$1 isn't there ($r, $(grep -s State /proc/$p/status || echo ended)): $(tail -5 "/tmp/$1.said") $(cat /tmp/bus.err)"
}
bring logind org.freedesktop.login1; bring polkit org.freedesktop.PolicyKit1
case $n in
  0) NVME=1 bash /run/test/75-firmware.sh || exit 1
    python3 -c '
import http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self): open("/tmp/sent", "a").write(self.path + "\n"); self.send_response(200); self.end_headers()
    do_GET = do_POST
http.server.HTTPServer(("127.0.0.1", 8099), H).serve_forever()' >/dev/null 2>&1 &
    pretend 200 4
    [ "$(ask devices "$webcam.get('version'), $webcam.get('update', {}).get('version'), $webcam.get('installable')")" = "('1.2.2', '1.2.4', True)" ] || no "Settings doesn't offer it: $(python3 $H devices | tail -1 | head -c 900)"
    id="$(ask devices "$webcam['id']")"
    update "$id" || no "it didn't go in: $(cat /tmp/upd)"; tail -1 /tmp/upd | grep -q '"ok": true' || no "$(cat /tmp/upd)"
    [ "$(ask devices "$webcam.get('version')")" = 1.2.4 ] || no "it still has $(ask devices "$webcam.get('version')")"
    [ "$(ask history "d['history'][0]['state'], d['history'][0]['from'], d['history'][0]['to']")" = "('done', '1.2.2', '1.2.4')" ] || no "the history: $(python3 $H history | tail -1 | head -c 600)"
    echo "76-firmware: an update goes in the way Settings does it, and the history says so"
    # the next one, with one before it that nobody was told about
    pretend 200 5; update "$id" || no "the second: $(cat /tmp/upd)"
    [ ! -s /tmp/sent ] || no "it told somebody: $(cat /tmp/sent)"
    echo "76-firmware: nothing about it is sent anywhere"
    # a slow one, and the power goes
    pretend 10000 5; update "$id" & sleep 6
    [ "$(ask history "d['history'][0]['state']")" = now ] || no "while it goes on the history says $(python3 $H history | tail -1 | head -c 400)"
    sync; echo b > /proc/sysrq-trigger; sleep 30 ;;
  1) pretend 200 5
    s="$(ask history "d['history'][0]['state'], 'plug it in again' in d['history'][0]['error']")"; [ "$s" = "('stopped', True)" ] || no "after the power cut the history says $s: $(python3 $H history | tail -1 | head -c 600)"
    id="$(ask devices "$webcam['id']")"; [ "$(ask devices "$webcam.get('update', {}).get('version')")" = 1.2.5 ] || no "it isn't offered again"
    update "$id" || no "again after the power cut: $(cat /tmp/upd)"
    [ "$(ask history "d['history'][0]['state']")" = done ] || no "then the history says $(python3 $H history | tail -1 | head -c 400)"
    echo "76-firmware: the power went in the middle: the PC started, the history said it was cut off, and it went in the second time" ;;
  *) no "started $n times" ;;
esac
S
"$here/run-disk.sh" "$w/fw.img" "$w/fw" "$w/fw.steps" -drive "file=$w/fw-drive.img,format=raw,if=none,id=n" -device nvme,drive=n,serial=PRETEND || { said fw | grep -a '7[56]-firmware' | tail -12; fail "firmware updates"; }
[ "$(said fw | grep -ac '^76-firmware')" -ge 3 ] || fail "not everything was tried: $(said fw | grep -a '7[56]-firmware' | tr '\n' ' ')"
rm -rf "${w:?}"/fw*.img "${w:?}/fw.steps" "${w:?}/cab"
echo "$(said fw | grep -a '^7[56]-firmware' | tr '\n' ' ')"
