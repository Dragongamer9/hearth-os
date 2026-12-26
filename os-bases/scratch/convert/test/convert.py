#!/usr/bin/env python3
"""Real packages of other systems made into Hearth's own, in a virtual PC with Hearth in it (tests.d isn't told: a proof).
  convert.py OUT DATA_DISK TOOLS_DISK RESULT.json [WHAT...]"""
import json
import os
import sys
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(here, '..', '..', 'session'))
from pc import Pc, check, say  # noqa: E402

OUT, DISK, TOOLS, RESULT = sys.argv[1:5]
pc = Pc('convert', ['-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1'], [DISK, TOOLS], memory=11000)
done = []


def finish():
    json.dump(done, open(RESULT, 'w'), indent=1)
    pc.run('sync; umount /run/tools')
    pc.p.kill()
    sys.exit(0 if done else 1)


if not check('it starts', pc.listen()):
    print(open('console-convert.log', errors='replace').read()[-3000:])
    finish()
pc.until('[ -e /run/hearth/started-ok ]', 120)
check('the internet is there', pc.until('curl -sI https://quay.io >/dev/null', 90), pc.run('curl -sSI https://quay.io 2>&1 | tail -3; ip -br addr; cat /etc/resolv.conf')[0])
say(pc.run('mkdir -p /run/tools; mount LABEL=TOOLS /run/tools || mount /dev/vdb /run/tools; ls /run/tools; df -h /data | tail -1; for b in bwrap labwc dbus-daemon grim curl; do command -v $b || echo "no $b"; done; ls -l /dev/dri; /usr/lib/libc.so.6 2>/dev/null | head -1')[0])
for what in sys.argv[5:]:
    t = time.time()
    how = ' '.join("'%s'" % w for w in what.split(' '))
    code = pc.run('cd /; HEARTH_CONVERT=/data/convert timeout -k 5 3000 /run/tools/hearth-convert make %s > /run/tools/last 2>&1' % how, 3100)[1]
    text = pc.run('tail -c 14000 /run/tools/last')[0]
    r = {}
    for l in reversed(text.splitlines()):  # (its last line)
        try:
            r = json.loads(l)
            if 'ok' in r:
                break
        except ValueError:
            pass
    done.append({'what': what, 'code': code, 'seconds': int(time.time() - t), 'answer': r, 'text': '' if r else text[-2500:]})
    json.dump(done, open(RESULT, 'w'), indent=1)
    say(what, json.dumps(r)[:1500] if r else text[-1500:])
    pc.run('mkdir -p /run/tools/pictures; cp /data/convert/pictures/*.png /run/tools/pictures/ 2>/dev/null; rm -rf /data/convert/try; df -h /data | tail -1')
# Nothing of it is anywhere but in its own folder.
check('nothing named /nix, and no other place, came to be on the PC', pc.run('ls -d /nix /opt/google /usr/share/code 2>/dev/null; ls /data')[0].split('\n')[0].strip() not in ('/nix', '/opt/google'), pc.run('ls /; ls /data')[0])
finish()
