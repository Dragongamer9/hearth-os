#!/bin/bash
# Firmware updates: nothing runs at rest; Settings' own helper asks, fwupd starts by itself and answers, a normal person too. It's only
# asked: nothing's firmware is ever written here.
# (one that has ended and that nobody has cleared away isn't running: in the tests PID 1 waits for this very file and clears nothing)
up() { local p; for p in $(pgrep -x fwupd); do grep -qs "^State:.Z" /proc/$p/status || return 0; done; return 1; }
wrong() { echo "75-firmware: WRONG: $1"; tail -20 /tmp/fwupd.said 2>/dev/null; exit 1; }
[ -x /usr/libexec/fwupd/fwupd ] || wrong "fwupd isn't in the system"
up && wrong "it runs though nobody asked"
H=/usr/share/nimbus/desktop/shell/hearth-firmware
python3 $H status > /tmp/fw.status 2>&1; grep -q '"fwupd": true' /tmp/fw.status || wrong "Settings doesn't see it: $(cat /tmp/fw.status)"
timeout 90 python3 $H devices > /tmp/fw.devices 2>/tmp/fwupd.said || wrong "the list of parts: $(cat /tmp/fw.devices)"
python3 -c 'import json; json.loads(open("/tmp/fw.devices").read().splitlines()[-1])["devices"]' || wrong "the parts it lists: $(head -c 1500 /tmp/fw.devices)"
# With a drive it knows how to ask (tests.d/76-firmware.sh puts one in the virtual PC): it's there, with the version it has.
if [ -n "$NVME" ]; then
  timeout 90 fwupdmgr get-devices --show-all --json > /tmp/fw.all 2>/tmp/fwupd.said || {
    # what it says of itself, for whoever has to find out why
    for p in $(pgrep -x fwupd); do kill $p; done; sleep 1
    timeout 20 /usr/libexec/fwupd/fwupd --verbose --immediate-exit > /tmp/fwupd.loud 2>&1
    grep -aiE 'fail|error|cannot|not found|added|disab|nvme|cpu' /tmp/fwupd.loud | cut -c1-180 | head -30; tail -5 /tmp/fwupd.loud | cut -c1-180
    wrong "all parts: $(head -c 300 /tmp/fw.all) $(tail -3 /tmp/fwupd.said)"
  }
  python3 - <<'P' || wrong "the NVMe drive isn't among them: $(head -c 1500 /tmp/fw.all)"
import json, sys
v = json.load(open('/tmp/fw.all'))['Devices']
print('75-firmware: %d parts: %s' % (len(v), ', '.join('%s %s' % (d.get('Name'), d.get('Version', '')) for d in v)[:400]))
sys.exit(0 if any('nvme' in str(d.get('Plugin', '')) and d.get('Version') for d in v) else 1)
P
fi
up || wrong "it answered but isn't running"
timeout 90 python3 $H security > /tmp/fw.security 2>&1 && grep -q '"hsi"' /tmp/fw.security || wrong "how well the firmware protects itself: $(cat /tmp/fw.security)"
timeout 60 python3 $H history > /tmp/fw.history 2>&1 && grep -q '"history"' /tmp/fw.history || wrong "the history: $(cat /tmp/fw.history)"
# somebody who's signed in (not root) may look too
runuser -u hearth -- env HOME=/tmp timeout 60 fwupdmgr get-devices --json >/tmp/fw.person 2>&1 || wrong "a normal person can't look: $(tail -3 /tmp/fw.person)"
# without a network: said, not hung
ip route show default 2>/dev/null | grep -q . || { timeout 120 fwupdmgr refresh --force > /tmp/fw.refresh 2>&1 && wrong "the list was refreshed without a network"; }
for p in $(pgrep -x fwupd); do kill $p; done; for _ in $(seq 40); do up || break; sleep 0.5; done   # (it puts its things away first)
L=/etc/fwupd/remotes.d/lvfs.conf; grep -q '^Enabled=true' $L || wrong "the LVFS isn't set up"
for k in AutomaticReports AutomaticSecurityReports; do grep -q "^$k=false" $L || wrong "$k isn't off: something about this PC would be sent by itself"; done
ls /etc/systemd/system/timers.target.wants /usr/lib/systemd/system /etc/hearth/services 2>/dev/null | grep -i fwupd && wrong "something looks for firmware by itself"
# from the USB stick: nothing of it starts, whoever asks, and Settings says why
if [ ! -e /run/hearth/from-stick ]; then : > /run/hearth/from-stick
  timeout 40 fwupdmgr get-devices --json > /tmp/fw.stick 2>&1 && wrong "it answers from the stick"
  python3 $H status | grep -q '"stick": true' || wrong "Settings doesn't know it's the stick"
  PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-admin firmware-update "$(printf 'b%.0s' $(seq 40))" > /tmp/fw.stick 2>&1; grep -q 'USB stick' /tmp/fw.stick || wrong "asked to put one in from the stick: $(cat /tmp/fw.stick)"
  up && wrong "it runs from the stick"; rm -f /run/hearth/from-stick
fi
echo "75-firmware: asked by Settings' helper, it starts, lists the parts and answers; nothing runs at rest, nothing is sent, nothing from the stick"
