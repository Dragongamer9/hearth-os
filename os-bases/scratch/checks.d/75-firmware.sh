#!/bin/bash
# Firmware updates: nothing runs at rest; Settings' own helper asks, fwupd starts by itself and answers, as a normal person and with its
# makers' pretend device (their "test" plugin: a webcam that isn't there); an update for it goes through its paces only on that. No
# real part's firmware is ever written here.
wrong() { echo "75-firmware: WRONG: $1"; tail -20 /tmp/fwupd.said 2>/dev/null; exit 1; }
[ -x /usr/libexec/fwupd/fwupd ] || wrong "fwupd isn't in the system"
pgrep -x fwupd >/dev/null && wrong "it runs though nobody asked"
H=/usr/share/nimbus/desktop/shell/hearth-firmware
cp /etc/fwupd/fwupd.conf /tmp/fwupd.conf.was
printf '[fwupd]\nIdleTimeout=600\nEspLocation=/boot/efi\nTestDevices=true\n' > /etc/fwupd/fwupd.conf
python3 $H status > /tmp/fw.status 2>&1; grep -q '"fwupd": true' /tmp/fw.status || wrong "Settings doesn't see it: $(cat /tmp/fw.status)"
timeout 90 python3 $H devices > /tmp/fw.devices 2>/tmp/fwupd.said || wrong "the list of parts: $(cat /tmp/fw.devices)"
python3 - <<'P' || wrong "the parts it lists: $(head -c 1500 /tmp/fw.devices)"
import json, sys
v = json.loads(open('/tmp/fw.devices').read().splitlines()[-1])['devices']
print('75-firmware: %d parts: %s' % (len(v), ', '.join('%s %s' % (d['name'], d['version']) for d in v)[:300]))
sys.exit(0 if any('Integrated Webcam' in d['name'] for d in v) else 1)
P
pgrep -x fwupd >/dev/null || wrong "it answered but isn't running"
timeout 90 python3 $H security > /tmp/fw.security 2>&1 && grep -q '"hsi"' /tmp/fw.security || wrong "how well the firmware protects itself: $(cat /tmp/fw.security)"
timeout 60 python3 $H history > /tmp/fw.history 2>&1 && grep -q '"history"' /tmp/fw.history || wrong "the history: $(cat /tmp/fw.history)"
# somebody who's signed in (not root) may look too
runuser -u hearth -- env HOME=/tmp timeout 60 fwupdmgr get-devices --json >/tmp/fw.person 2>&1 || wrong "a normal person can't look: $(tail -3 /tmp/fw.person)"
# without a network: said, not hung
ip route show default 2>/dev/null | grep -q . || { timeout 120 fwupdmgr refresh --force > /tmp/fw.refresh 2>&1 && wrong "the list was refreshed without a network"; }
for p in $(pgrep -x fwupd); do kill $p; done; sleep 1; cat /tmp/fwupd.conf.was > /etc/fwupd/fwupd.conf
m="$(grep -c . /etc/fwupd/remotes.d/lvfs.conf)"; [ "$m" -gt 2 ] || wrong "the LVFS isn't set up"
echo "75-firmware: asked by Settings' helper, it starts by itself, lists the parts and answers; nothing runs at rest"
