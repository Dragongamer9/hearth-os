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
def tool(line, limit=900, out='/run/tools/last'):
    """hearth-convert, and what it answered."""
    code = pc.run('cd /; HEARTH_CONVERT=/data/convert timeout -k 5 %d /run/tools/hearth-convert %s > %s 2>&1' % (limit, line, out), limit + 60)[1]
    t = pc.run('tail -c 9000 ' + out)[0]
    for l in reversed(t.splitlines()):
        try:
            r = json.loads(l)
            if 'ok' in r:
                return r if r['ok'] else dict(r, code=code)
        except ValueError:
            pass
    return {'ok': False, 'error': t[-600:], 'code': code}


def the_file():
    """One signed file: made, checked, put in, used, changed (refused), a newer one, one press back, off again."""
    c = lambda what, good, more='': done.append({'check': what, 'good': bool(check(what, good, more)), 'more': '' if good else str(more)[:900]})
    for what, app, me in (('deb:htop', 'deb-htop', 'converted.deb.htop'), ('deb:gnome-calculator', 'deb-gnome-calculator', 'converted.deb.gnome-calculator'), ('nix:gnome-calculator', 'nix-gnome-calculator', 'converted.nix.gnome-calculator')):
        r = tool("make '%s'" % what, 3000)
        c('%s is made' % what, r.get('ok') and r['result'].get('kind') in ('light', 'own'), r)
        t = time.time()
        packed = tool('pack ' + app, 3000)
        p = packed.get('result', {})
        files = p.get('files', [])
        c('and is one file', files, packed)
        say('packed in %d s: %s' % (time.time() - t, pc.run('ls -l /data/convert/out | awk \'{print $5,$9}\'')[0].replace('\n', ' · ')))
        if not files:
            continue
        r = tool('check ' + files[-1])
        c('who made it is said: this PC', r.get('result', {}).get('who') == 'Converted on this PC', r)
        r = tool('install ' + ' '.join(files))
        c('it goes in', r.get('ok'), r)
        r = tool('try ' + me)
        c('it starts from its file, and answers', r.get('ok') and r['result'].get('ok'), r)
    say(pc.run('ls -l /run/hearth/packages /run/hearth/packages/share/applications; cat /run/hearth/packages/share/applications/*alculator*.desktop | grep -E "^(Exec|Icon|Name)="; grep hearth/packages /proc/mounts | cut -c1-120; cat /data/convert/installed/state.json')[0])
    f = pc.run('ls /data/convert/out/converted.deb.htop-*.hearth')[0].split()[0]
    pc.run('cp %s /data/bad.hearth; printf X | dd of=/data/bad.hearth bs=1 seek=300000 conv=notrunc 2>/dev/null' % f)
    before = pc.run('cat /data/convert/installed/state.json')[0]
    r = tool('install /data/bad.hearth')
    c('a file that was changed is refused, in words', not r.get('ok') and 'signed' in str(r.get('error')), r)
    pc.run('head -c 200000 %s > /data/bad.hearth' % f)
    r = tool('install /data/bad.hearth')
    c('and one that is cut off', not r.get('ok'), r)
    c('and nothing changed by it', pc.run('cat /data/convert/installed/state.json')[0] == before)
    # A newer one (the same program under a newer number), and one press back.
    pc.run("""sed -i 's/"version": "[^"]*"/"version": "99"/' /data/convert/apps/deb-htop/app.json""")
    p = tool('pack deb-htop').get('result', {})
    r = tool('install ' + ' '.join(p.get('files', ['none'])))
    c('a newer one takes its place', '"converted.deb.htop": "99"' in pc.run('cat /data/convert/installed/state.json')[0], r)
    r = tool('back')
    c('one press back: the one from before is used', r.get('ok') and '"converted.deb.htop":"99"' not in str(tool('start')).replace("'", '"').replace(' ', ''), r)
    c('and it starts', tool('try converted.deb.htop').get('result', {}).get('ok'))
    r = tool('remove system.deb')
    c('what others stand on is not taken off', not r.get('ok') and 'needs it' in str(r.get('error')), r)
    # Another PC's: its key isn't ours.
    pc.run('mv /data/convert/key /data/convert/key.ours')
    r = tool('install ' + f)
    c("one converted on another PC isn't put in without a yes", not r.get('ok') and 'another PC' in str(r.get('error')), r)
    pc.run('mv /data/convert/key.ours /data/convert/key')
    # As after a restart: nothing of it is open yet.
    pc.run('for m in $(grep hearth/packages /proc/mounts | cut -d" " -f2); do umount $m; done; rm -rf /run/hearth/packages')
    r = tool('start')
    c('after a restart all of it is there again', r.get('ok') and not r['result']['left_off'] and tool('try converted.nix.gnome-calculator').get('result', {}).get('ok'), r)
    # One that's damaged on the drive is left out, and the others are there.
    pc.run('for m in $(grep hearth/packages /proc/mounts | cut -d" " -f2); do umount $m; done; rm -rf /run/hearth/packages; f=$(ls /data/convert/installed/converted.deb.htop/*.hearth | grep -v 99); printf XXXX | dd of=$f bs=1 seek=300000 conv=notrunc 2>/dev/null')
    r = tool('start')
    c('a damaged one is left out and said, the others are there', r.get('ok') and [x['id'] for x in r['result']['left_off']] == ['converted.deb.htop'], r)
    r = tool('remove converted.nix.gnome-calculator')
    c('one that is taken off is gone, with its files and its menu entry', r.get('ok') and not pc.run('ls -d /data/convert/installed/converted.nix.gnome-calculator /run/hearth/packages/share/applications/converted.nix* 2>/dev/null')[0].strip(), r)
    c('nothing of it is anywhere else', 'nix' not in pc.run('ls /')[0].split() and not pc.run('ls /opt 2>/dev/null')[0].strip())


if sys.argv[5:] == ['FILE']:
    the_file()
    finish()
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
