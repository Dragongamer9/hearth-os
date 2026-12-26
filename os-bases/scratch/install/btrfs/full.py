#!/usr/bin/env python3
"""In the virtual PC: fills a Btrfs that was made smaller than its partition until nothing fits, then lets it grow into what was kept back.
   full.py PARTITION KEPT_MB      Goes on by itself after each restart (its place is in /data/system/full). tests.d/86-btrfs-full.sh"""
import errno
import json
import os
import re
import subprocess
import sys
import time

DEV, KEPT = sys.argv[1], int(sys.argv[2])
AT, PLACE = '/run/full', '/data/system/full'
FILLS = ('large', 'tiny', 'tiny-then-large', 'large-then-tiny', 'pictures')      # (pictures: snapshots that hold what was written over)
WAYS = ('at-once', 'restart', 'power-cut')
PART = 1 << 20
ONCE = 'once' in sys.argv[3:]        # (all of it in one step: what went wrong)


def sh(cmd, ok=True):
    p = subprocess.run(cmd, shell=True, capture_output=True, text=True)
    t = (p.stdout + p.stderr).strip()
    if ok and p.returncode:
        wrong('%s: %s' % (cmd, t[-300:]))
    return p.returncode, t


def say(*w):
    print('FULL', *w, flush=True)


def wrong(what):
    say('WRONG', what)
    for l in sh('dmesg | grep -i btrfs | tail -12', False)[1].split('\n'):
        say('  kernel:', l)
    say(sh('btrfs filesystem usage -b %s' % AT, False)[1].replace('\n', ' | ')[:1500])
    sys.exit(1)


def state(**new):
    s = json.load(open(PLACE)) if os.path.exists(PLACE) else {'n': 0, 'step': 'fill'}
    if new:
        s.update(new)
        with open(PLACE + '.new', 'w') as f:
            json.dump(s, f)
            f.flush()
            os.fsync(f.fileno())
        os.rename(PLACE + '.new', PLACE)
        os.sync()
    return s


def usage():
    t = sh('btrfs filesystem usage -b %s' % AT)[1]
    n = lambda k: int(re.search(k + r':\s+(\d+)', t)[1])
    k = {m[1]: (int(m[2]), int(m[3])) for m in re.finditer(r'^(Data|Metadata|System),\w+: Size:(\d+), Used:(\d+)', t, re.M)}
    return {'size': n('Device size'), 'unallocated': n('Device unallocated'), 'data': k.get('Data', (0, 0)), 'metadata': k['Metadata'], 'reserve': n(r'Global reserve')}


def told(u):
    mb = lambda v: v >> 20
    return '%d MB big, %d MB in no use; files %d of %d MB, records %d of %d MB, %d kept aside for itself' % (
        mb(u['size']), mb(u['unallocated']), mb(u['data'][1]), mb(u['data'][0]), mb(u['metadata'][1]), mb(u['metadata'][0]), mb(u['reserve']))


def until_full(folder, make):
    """Makes one after the other until there's no room; how many."""
    n = 0
    try:
        os.makedirs('%s/%s' % (AT, folder), exist_ok=True)
        while True:
            if n % 5000 == 0:
                os.makedirs('%s/%s/%d' % (AT, folder, n // 5000), exist_ok=True)
            make('%s/%s/%d/%d' % (AT, folder, n // 5000, n))
            n += 1
    except OSError as e:
        if e.errno not in (errno.ENOSPC, errno.EDQUOT):
            wrong('filling: %s' % e)
    return n


def big(size, really):
    block = os.urandom(PART)

    def make(p):
        f = os.open(p, os.O_CREAT | os.O_WRONLY)
        try:
            if really:
                left = size
                while left > 0:
                    left -= os.write(f, block[:min(left, PART)])
                os.fsync(f)
            else:
                os.posix_fallocate(f, 0, size)
        finally:
            os.close(f)
    return make


def small(size):
    rnd = open('/dev/urandom', 'rb')

    def make(p):
        with open(p, 'wb') as f:
            f.write(rnd.read(size) if size else b'')
    return make


def leave(mb):
    """All but this much in files: at once, by asking for the room."""
    free = usage()['unallocated'] - (mb << 20)
    os.makedirs(AT + '/most', exist_ok=True)
    i = 0
    while free > 1 << 30:
        big(1 << 30, False)('%s/most/%d' % (AT, i))
        free -= 1 << 30
        i += 1


def the_last_bit():
    """Nothing at all may fit any more, not even an empty file."""
    got = []
    for k in range(6):
        os.sync()
        n = [until_full('last%d-%s' % (k, w), m) for w, m in (('1m', big(PART, True)), ('4k', big(4096, True)), ('inline', small(1800)), ('empty', small(0)))]
        got.append(n)
        if not sum(n):
            break
    say('  the last bit, round by round (1 MB, 4 KB, tiny, empty):', got)
    if sum(got[-1]):
        wrong('it never got full')


def fill(how):
    if how == 'large':
        leave(1500)
        say('  %d large files' % until_full('large', big(64 << 20, True)))
    elif how == 'tiny':
        if usage()['size'] > 20 << 30:
            leave(9000)
        t = time.time()
        n = until_full('tiny', small(1800))
        say('  %d tiny files in %d s' % (n, time.time() - t))
    elif how == 'tiny-then-large':
        n = 0
        try:
            for n in range(400000):
                if n % 5000 == 0:
                    os.makedirs('%s/some/%d' % (AT, n // 5000))
                small(1800)('%s/some/%d/%d' % (AT, n // 5000, n))
        except OSError:
            pass
        os.sync()
        leave(1000)
        say('  %d tiny, then %d large ones' % (n + 1, until_full('large', big(16 << 20, True))))
    elif how == 'large-then-tiny':
        leave(2600)
        say('  most of it large, then %d tiny files' % until_full('tiny', small(1800)))
    elif how == 'pictures':
        sh('btrfs subvolume create %s/home' % AT)
        leave(3000)
        os.makedirs(AT + '/home/d')
        block = os.urandom(PART)
        for i in range(400):
            with open('%s/home/d/%d' % (AT, i), 'wb') as f:
                f.write(block)
        os.sync()
        k = 0
        try:
            while True:
                if sh('btrfs subvolume snapshot -r %s/home %s/picture%d' % (AT, AT, k), False)[0]:
                    break
                for i in range(400):
                    with open('%s/home/d/%d' % (AT, i), 'r+b') as f:
                        f.write(block[k % 997:] + block[:k % 997])
                        f.flush()
                        os.fsync(f.fileno())
                k += 1
        except OSError as e:
            if e.errno != errno.ENOSPC:
                wrong('writing over: %s' % e)
        say('  written over %d times, each time held by a snapshot' % k)
    the_last_bit()


def writable():
    return 'rw' in [l.split()[3] for l in open('/proc/self/mounts') if l.split()[1] == AT][0].split(',')


def grow(how, way, after):
    """The thing itself."""
    if not writable():
        wrong('%s, %s: it can only be read, before it could grow' % (how, way))
    was = usage()
    say('%s, %s: full: %s' % (how, way, told(was)))
    for what, do in (('a folder', lambda: os.mkdir(AT + '/new-folder')), ('an empty file', lambda: small(0)(AT + '/new-file'))):
        try:
            do()
            say('  (%s still fits)' % what)
        except OSError as e:
            say('  %s: %s' % (what, e.strerror))
    t = time.time()
    # In two steps, so that its records and people's files each get some of it. On a drive of 50 GB and more Btrfs hands out room a GB at a time, and
    # records twice: given all 2 GB at once, the first tiny file took them whole for records, and a file of 40 KB had no room (Dec 26, 2026).
    code, said = (0, '')
    if ONCE:
        code, said = sh('btrfs filesystem resize max %s && btrfs filesystem sync %s' % (AT, AT), False)
    else:
        code, said = sh('btrfs filesystem resize +512M %s && btrfs filesystem sync %s' % (AT, AT), False)
        if not code:
            try:
                # Folders: they need records only. (A file, however tiny, first gets room for what's in it: it took the whole step for files.)
                for i in range(200):
                    os.mkdir('%s/.room-%d' % (AT, i))
                    os.rmdir('%s/.room-%d' % (AT, i))
                os.sync()
                say('  the first step: %s' % told(usage()))
            except OSError as e:
                wrong('%s, %s: the first step gave no room for records: %s' % (how, way, e))
            code, said = sh('btrfs filesystem resize max %s && btrfs filesystem sync %s' % (AT, AT), False)
        if not code:
            try:
                big(1 << 20, True)(AT + '/.room-files')
            except OSError as e:
                wrong('%s, %s: the second step gave no room for files: %s' % (how, way, e))
            os.remove(AT + '/.room-files')
            os.sync()
    if code:
        wrong('%s, %s: IT DOES NOT GROW: %s' % (how, way, said))
    now = usage()
    say('  grown in %.2f s: %s' % (time.time() - t, told(now)))
    if now['size'] - was['size'] < (KEPT - 8) << 20 or not writable():
        wrong('%s, %s: it said yes, and is %d MB bigger' % (how, way, (now['size'] - was['size']) >> 20))
    # what a person needs then: signing in writes small files, deleting has to work, and what was freed can be used
    try:
        os.makedirs(AT + '/signed-in')
        for i in range(3000):
            small(900)('%s/signed-in/%d' % (AT, i))
        small(40000)(AT + '/signed-in/settings')
        os.sync()
    except OSError as e:
        wrong('%s, %s: grown, and signing in still has no room: %s' % (how, way, e))
    for d in ('most', 'large', 'tiny', 'some'):
        if os.path.isdir(AT + '/' + d) and os.listdir(AT + '/' + d):
            t = time.time()
            sh('rm -rf %s/%s/%s' % (AT, d, sorted(os.listdir(AT + '/' + d))[0]))
            say('  deleting some of %s: %.1f s' % (d, time.time() - t))
    if how == 'pictures':
        sh('btrfs subvolume delete -c %s/picture0' % AT)
        sh('timeout 300 btrfs subvolume sync %s' % AT)
    os.sync()
    try:
        big(100 << 20, True)(AT + '/after')
    except OSError as e:
        wrong('%s, %s: room was made, and it can not be used: %s (%s)' % (how, way, e.strerror, told(usage())))
    if not writable():
        wrong('%s, %s: it can only be read, after growing' % (how, way))
    code, said = sh('btrfs scrub start -B %s' % AT, False)
    if code or 'no errors found' not in said:
        wrong('%s, %s: read all of it: %s' % (how, way, said.replace('\n', ' | ')))
    sh('umount ' + AT)
    code, said = sh('btrfs check --readonly %s' % DEV, False)
    if code or 'no error found' not in said:
        wrong('%s, %s: checked: %s' % (how, way, said[-900:].replace('\n', ' | ')))
    say('RIGHT %s, %s%s' % (how, way, after))


def mount():
    t = time.time()
    code, said = sh('mount -t btrfs -o noatime,compress=zstd:1 %s %s' % (DEV, AT), False)
    if code:
        wrong('a start: it can not be opened: %s' % said)
    say('  opened in %.1f s' % (time.time() - t))


BUSY = '''
import os, sys
at, i = sys.argv[1], 0
def tried(f, *a):
    try: f(*a)
    except OSError: pass
while True:
    i += 1
    tried(lambda: open('%s/w%d' % (at, i % 50), 'wb').write(os.urandom(30000)))
    tried(os.remove, '%s/w%d' % (at, (i + 25) % 50))
    tried(os.rename, '%s/w%d' % (at, i % 50), '%s/v%d' % (at, i % 50))
    if i % 40 == 0: tried(os.sync)
'''

os.makedirs(AT, exist_ok=True)
s = state()
while s['n'] < len(FILLS) * len(WAYS):
    how, way = FILLS[s['n'] // len(WAYS)], WAYS[s['n'] % len(WAYS)]
    if s['step'] == 'fill':
        size = int(open('/sys/class/block/%s/size' % os.path.basename(DEV)).read()) * 512 - (KEPT << 20)
        sh('blkdiscard -f %s' % DEV, False)
        sh('mkfs.btrfs -q -f -L full --byte-count %d %s' % (size // 65536 * 65536, DEV))
        mount()
        say('---- %s, %s' % (how, way))
        fill(how)
        if way == 'restart':
            os.sync()
            sh('umount ' + AT)
            state(step='grow')
            sys.exit(10)
        if way == 'power-cut':
            state(step='grow')
            # somebody goes on writing and deleting, and then there's no power
            subprocess.Popen(['python3', '-c', BUSY, AT])
            time.sleep(35)
            open('/proc/sysrq-trigger', 'w').write('b')
            time.sleep(60)
            wrong('the power did not go')
        grow(how, way, '')
    else:
        mount()
        grow(how, way, ' (opened again in a new start)')
    s = state(n=s['n'] + 1, step='fill')
say('EVERY-WAY-GROWN')
