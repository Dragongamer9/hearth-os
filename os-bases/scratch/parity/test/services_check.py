#!/usr/bin/env python3
"""Hearth's own services in the started system (checks.d/59-hearth-services.sh)."""
import json
import os
import shutil
import subprocess
import sys
import time

T = '/tmp/59-services'
NIMBUS = '/usr/libexec/nimbus/'
bad = []


def run(argv, timeout=60, **kw):
    try:
        r = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=timeout, **kw)
        return r.returncode, r.stdout
    except (OSError, subprocess.TimeoutExpired) as e:
        return 1, str(e)


def check(what, good, more=''):
    print(('ok: ' if good else 'WRONG: ') + what + (' · ' + ' '.join(str(more).split())[:700] if more and not good else ''), flush=True)
    if not good:
        bad.append(what)
    return good


def until(f, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        if f():
            return True
        time.sleep(0.3)
    return False


def ask(*a, inp=None):
    code, out = run(['python3', NIMBUS + a[0]] + list(a[1:]), input=inp)
    try:
        return json.loads(out.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return {'said': out, 'code': code}


def active(unit):
    return run(['systemctl', 'is-active', unit])[1].strip()


def swap_mb():
    return next((int(l.split()[2]) // 1024 for l in open('/proc/swaps') if 'zram0' in l), 0)


lines = [l.split() for l in open('/usr/share/hearth/checks/services.list') if l.strip() and not l.startswith('#')]
listed = [w for w in lines if w[0] != 'stick']
from_stick = [w[1] for w in lines if w[0] == 'stick']
lost = [w[1] for w in listed if w[0] in ('on', 'there') and not any(os.path.exists('/usr/lib/systemd/%s/%s' % (s, w[1])) for s in ('system', 'user'))]
check('every service on the list is here', not lost, lost)
for u in ('hearth-memory', 'hearth-diskguard', 'hearth-memguard'):
    check('%s starts by itself' % u, run(['systemctl', 'is-enabled', u])[1].strip() == 'enabled' and until(lambda: active(u) == 'active', 30), run(['systemctl', 'status', u])[1])
check('SSDs are told once a week which space is free', active('fstrim.timer') == 'active' and '/data' in open('/usr/lib/systemd/system/fstrim.service').read(), run(['systemctl', 'status', 'fstrim.timer'])[1])

# What you set in Settings › Memory is back at the next start (red flag 9): put away as a start would find it, then the service.
was = swap_mb()
st = ask('hearth-memory', 'status')
check('packed memory is on', was > 0 and st.get('swapfile', {}).get('path', '').startswith('/var/lib/'), st)
r = ask('hearth-memory', 'set', inp='{"zram": {"on": true, "gb": 2, "algo": "lz4"}}')
if r.get('ok') is not True:
    r = ask('hearth-memory', 'set', '{"zram": {"on": true, "gb": 2, "algo": "lz4"}}')
check('its size is changed', r.get('ok') is True and 2000 < swap_mb() < 2100, r)
# While something has it open (udev does, for a moment, each time it changes) the kernel won't change it: that's waited for...
holder = subprocess.Popen(['python3', '-c', 'import time; f = open("/dev/zram0", "rb"); print("held", flush=True); time.sleep(3)'], stdout=subprocess.PIPE, text=True)
holder.stdout.readline()
r = ask('hearth-memory', 'set', inp='{"zram": {"on": true, "gb": 1, "algo": "lz4"}}')
check('its size is changed though it was held for a moment', 1000 < swap_mb() < 1050 and not any('zram' in n or 'Compressed' in n for n in r.get('notes', [])), (swap_mb(), r))
holder.wait()
# ... and when it's never let go, packed memory stays on as it was, and it's said.
holder = subprocess.Popen(['python3', '-c', 'import time; f = open("/dev/zram0", "rb"); print("held", flush=True); time.sleep(60)'], stdout=subprocess.PIPE, text=True)
holder.stdout.readline()
r = ask('hearth-memory', 'set', inp='{"zram": {"on": true, "gb": 2, "algo": "lz4"}}')
check('held for good it stays on as it was, and that is said', 1000 < swap_mb() < 1050 and any('applies at the next restart' in n for n in r.get('notes', [])), (swap_mb(), r))
holder.kill()
holder.wait()
# (put back by hand to how a start finds it; the kernel says busy while udev still looks at it)
run(['swapoff', '/dev/zram0'])


def emptied():
    try:
        with open('/sys/block/zram0/reset', 'w') as f:
            f.write('1')
        return True
    except OSError:
        return False


check('packed memory is emptied for the next check', until(emptied))
run(['/bin/sh', '/usr/lib/hearth/zram-start'])
other = swap_mb()
run(['systemctl', 'restart', 'hearth-memory'])
check('and a new start brings your size back', until(lambda: 2000 < swap_mb() < 2100), '%s then %s: %s' % (other, swap_mb(), run(['journalctl', '-u', 'hearth-memory', '-n', '20'])[1]))
os.path.exists('/etc/hearth/memory.json') and os.remove('/etc/hearth/memory.json')
for f in ('/etc/hearth/memory.json.bak',):
    os.path.exists(f) and os.remove(f)
run(['systemctl', 'restart', 'hearth-memory'])

# Cores for games: its service runs only while it's chosen.
check('nothing waits for games until you choose cores for them', active('hearth-gamecores') != 'active', '')
r = ask('hearth-hwset', 'set', 'game.cores', '0-1')
check('chosen, it runs', r.get('ok') is True and until(lambda: active('hearth-gamecores') == 'active'), [r, run(['systemctl', 'status', 'hearth-gamecores'])[1]])
r = ask('hearth-hwset', 'set', 'game.cores', 'off')
check('and off again it ends', r.get('ok') is True and until(lambda: active('hearth-gamecores') != 'active'), r)
for f in ('/etc/hearth/hardware.json', '/etc/hearth/hardware.json.bak'):
    os.path.exists(f) and os.remove(f)

# As if started from the USB stick: what writes, swaps, trims or checks doesn't start, whoever asks, and no swap file is made.
mine = [u for u in from_stick if os.path.exists('/usr/lib/systemd/system/' + u)]
run(['systemctl', 'stop'] + mine)
made = not os.path.exists('/run/hearth/from-stick')
if made:
    open('/run/hearth/from-stick', 'w').write('sdz\n')
for u in mine:
    run(['systemctl', 'start', u])
time.sleep(2)
up = [u for u in mine if active(u) not in ('inactive',)]
r = ask('hearth-memory', 'swapfile', '1')
check('from the USB stick %d of them stay off' % len(mine), len(mine) >= 4 and not up, up)
check('and no swap file is made there', 'USB stick' in json.dumps(r) and not os.path.exists('/var/lib/swap') and not any('/swap' in l for l in open('/proc/swaps')), r)
if made:
    os.remove('/run/hearth/from-stick')
run(['systemctl', 'start', 'hearth-memory', 'hearth-memguard', 'hearth-diskguard'])
check('and on a PC of its own they start', until(lambda: active('hearth-memguard') == 'active' and active('hearth-memory') == 'active'), '')

# Yours, in a session of your own.
shutil.rmtree(T, ignore_errors=True)
os.makedirs(T + '/home/Documents')
os.makedirs(T + '/run', mode=0o700)
open(T + '/home/Documents/zebra crossing.txt', 'w').write('stripes')
open(T + '/session.sh', 'w').write(r'''cd "$HOME"
s() { systemctl --user "$@"; }
is() { echo "$1: $(s is-active $1) $(s is-failed $1)"; }
shell=/usr/share/nimbus/desktop/shell
echo "TIMERS $(s list-timers --all 2>&1 | grep -o 'hearth-[a-z-]*\.timer' | sort -u | tr '\n' ' ')"
sleep 4
s start hearth-search.service
for i in $(seq 60); do python3 $shell/hearth-search query zebra 2>/dev/null | grep -q crossing && break; sleep 0.5; done
echo "FOUND $(python3 $shell/hearth-search query zebra)"
echo "SEARCH $(is hearth-search)"
HEARTH_INPUT='{"indexing": false}' python3 $shell/hearth-search prefs-set >/dev/null
s stop hearth-search; sleep 1; s start hearth-search; sleep 3
echo "SEARCHOFF $(is hearth-search)"
for u in hearth-app-history hearth-net-today hearth-restore-points hearth-files-autoconnect hearth-claude-update hearth-disks-health hearth-saves-auto hearth-mods-remount hearth-briefcase-sync hearth-remap hearth-mouse hearth-lights hearth-g15; do
  s start $u.service; for i in $(seq 100); do case "$(s is-active $u)" in activating) sleep 0.3 ;; *) break ;; esac; done
  echo "UNIT $u $(s is-active $u) $(s is-failed $u) $(s show -p ExecMainStatus --value $u) · $(journalctl --user -u $u -n 4 2>/dev/null | tail -4 | tr '\n' ' ' | cut -c1-300)"
done
echo "CONNECT $(is hearth-connect)"
echo "PLAYERS $(is hearth-counter)"
''')
run(['chown', '-R', '1000:1000', T])
env = ['env', '-i', 'HOME=%s/home' % T, 'USER=hearth', 'LOGNAME=hearth', 'XDG_RUNTIME_DIR=%s/run' % T, 'PATH=/usr/bin:/bin', 'LC_ALL=C.UTF-8', 'PYTHONDONTWRITEBYTECODE=1']
code, out = run(['runuser', '-u', 'hearth', '--'] + env + ['/bin/hearth-session', 'bash', T + '/session.sh'], timeout=240)
said = {}
for l in out.splitlines():
    w = l.split(' ', 1)
    if w[0].isupper():
        said.setdefault(w[0], []).append(w[1] if len(w) > 1 else '')
want = {w[1] for w in listed if w[0] == 'on' and w[1].endswith('.timer')}
got = set(' '.join(said.get('TIMERS', [''])).split())
check('your timers are set at sign-in', want <= got, 'not: %s; %s' % (sorted(want - got), out[-600:]))
check("the app menu's search finds a file by its name", 'zebra crossing.txt' in ' '.join(said.get('FOUND', [])), out[-900:])
check('its service runs', ' active' in ' '.join(said.get('SEARCH', [])), said.get('SEARCH'))
check('turned off, it stays off, and that is no fault', ' inactive' in ' '.join(said.get('SEARCHOFF', [])) and 'failed' not in ' '.join(said.get('SEARCHOFF', [])), said.get('SEARCHOFF'))
for l in said.get('UNIT', []):
    w = l.split()
    check('%s does its work, or isn\'t wanted' % w[0], w[1] in ('inactive', 'active') and w[2] != 'failed', l)
check('that many were tried', len(said.get('UNIT', [])) == 13, out[-900:])
check('Phone link waits until it is turned on', ' inactive' in ' '.join(said.get('CONNECT', [])) and 'failed' not in ' '.join(said.get('CONNECT', [])), said.get('CONNECT'))
check('a test is never counted as a player', ' inactive' in ' '.join(said.get('PLAYERS', [])), said.get('PLAYERS'))
shutil.rmtree(T, ignore_errors=True)
print('services: ' + ('%d wrong' % len(bad) if bad else 'everything worked'))
sys.exit(1 if bad else 0)
