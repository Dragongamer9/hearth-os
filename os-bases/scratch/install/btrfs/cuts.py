#!/usr/bin/env python3
"""The power going at any moment of a PC with Btrfs in use, on a drive that loses what it hadn't really written yet. run-disk.sh (WRITES=) kept every
write; here all up to the last flush is on the drive, and of what came after it all, none, or any part. In each: Btrfs' own check finds nothing
wrong, it opens, and everything that was said to be saved is there, whole: the pages are saved one after the other, so there are never fewer than
at a cut before, and none is missing in between.   sudo cuts.py BEFORE.img WRITES COUNT DIR [STARTS]   STARTS of them are left as DIR/cut-N.img, to start"""
import os
import random
import re
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
from powercut import SECTOR, table, writes  # noqa: E402

rnd = random.Random(20261228)
sh = lambda *a: subprocess.run(a, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def put(f, w):
    at, data, count = w
    f.seek(at * SECTOR)
    if data is not None:
        f.write(data)
        return
    left = count * SECTOR           # a discard: gone
    if left > 64 << 20:
        f.flush()
        sh('fallocate', '-p', '-o', str(at * SECTOR), '-l', str(left), f.name)
        return
    while left:
        k = min(left, 1 << 22)
        f.write(bytes(k))
        left -= k


def look(img, at, size, top):
    """(what's wrong, pages there)"""
    loop = sh('losetup', '-f', '--show', '-o', str(at), '--sizelimit', str(size), img).stdout.strip()
    try:
        c = sh('btrfs', 'check', '--readonly', loop)
        if c.returncode or 'no error found' not in c.stdout:
            return 'btrfs check: ' + ' | '.join(c.stdout.strip().splitlines()[-8:]), 0
        m = sh('mount', '-t', 'btrfs', loop, top)
        if m.returncode:
            return 'it does not open: ' + m.stdout.strip() + ' ' + ' | '.join(sh('dmesg').stdout.splitlines()[-4:]), 0
        try:
            d = top + '/home/sam/Documents/pages'
            have = sorted(int(n) for n in os.listdir(d)) if os.path.isdir(d) else []
            for n in have:
                with open('%s/%d' % (d, n)) as f:
                    t = f.read()
                # (the newest may be there empty or in part: it was being written)
                if t != 'page %d\n' % n * 40 and n != have[-1]:
                    return 'page %d is not whole (%d letters), and %d are there' % (n, len(t), len(have)), 0
            if have and have != list(range(have[-1] + 1)):
                return 'a page is missing in between: %s' % (sorted(set(range(have[-1] + 1)) - set(have))[:5]), 0
            for s in os.listdir(top + '/home/.hearth-snapshots') if os.path.isdir(top + '/home/.hearth-snapshots') else []:
                if sh('grep', '-rq', 'Dear Mom', '%s/home/.hearth-snapshots/%s/sam/Documents/letter' % (top, s)).returncode:
                    return 'the snapshot %s has not got the letter' % s, 0
            with open(top + '/home/sam/Documents/letter') as f:
                if f.read() != 'Dear Mom\n':
                    return 'the letter is not whole', 0
            return '', max(0, len(have) - 1)
        finally:
            sh('umount', top)
    finally:
        sh('losetup', '-d', loop)


def main():
    before, log, count, folder = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
    starts = int(sys.argv[5]) if len(sys.argv) > 5 else 0
    with open(before, 'rb') as f:
        def read(at, n):
            f.seek(at)
            return f.read(n)
        at, size = table(read)['HEARTH-DATA']
    lo, hi = at // SECTOR, (at + size) // SECTOR
    # (to be fair to the moments that are over at once: half anywhere, half close to a write to its first block, where a step is finished)
    ours, firsts = [], []
    for i, (s, data, n, _) in enumerate(writes(log)):
        if n and lo <= s < hi:
            ours.append(i)
            if s <= lo + 128 < s + n:
                firsts.append(i)
    print('%d writes to it, %d finished steps' % (len(ours), len(firsts)))
    if len(ours) < 500 or len(firsts) < 20:
        sys.exit('too few writes: the test did not do what it is for')
    mine = set(ours)
    near = sorted({k for i in firsts for k in (i - 1, i, i + 1) if k in mine})
    chosen = set(rnd.sample(ours, count // 2)) | set(rnd.sample(near, min(len(near), count - count // 2)))
    keep = set(rnd.sample(sorted(chosen), min(starts, len(chosen))))
    kept, cut, top = os.path.join(folder, 'kept.img'), os.path.join(folder, 'cut.img'), os.path.join(folder, 'top')
    os.makedirs(top, exist_ok=True)
    sh('cp', '--sparse=always', before, kept)
    waiting, bad, n, least = [], [], 0, 0
    f = open(kept, 'r+b')
    for i, (s, data, c, flush) in enumerate(writes(log)):
        if c:
            waiting.append((s, data, c))
        if i in chosen:
            n += 1
            f.flush()
            subprocess.run(['cp', '--sparse=always', kept, cut], check=True)
            how, some = rnd.choice([('all', lambda k: True), ('none', lambda k: False), ('some', lambda k: rnd.random() < 0.5), ('the last only', lambda k: k == len(waiting) - 1)])
            with open(cut, 'r+b') as o:
                for k, w in enumerate(waiting):
                    if some(k):
                        put(o, w)
            if i in keep:
                subprocess.run(['cp', '--sparse=always', cut, os.path.join(folder, 'cut-%d.img' % n)], check=True)
            wrong, pages = look(cut, at, size, top)
            if not wrong and pages < least:
                wrong = '%d pages, and %d were saved for good before' % (pages, least)
            if how == 'none' and not wrong:
                least = max(least, pages)       # (what's there without anything that was on its way is there for good)
            print('%s %d: after write %d, %s of %d on their way: %s' % ('WRONG' if wrong else 'right', n, i, how, len(waiting), wrong or '%d pages' % pages), flush=True)
            if wrong:
                bad.append(n)
            os.remove(cut)
        if flush:
            for w in waiting:
                put(f, w)
            waiting = []
    f.close()
    os.remove(kept)
    print('KEPT the power gone at %d moments: %d wrong; %d pages saved for good at the last' % (n, len(bad), least))
    sys.exit(1 if bad or n < count // 2 or least < 50 else 0)


if __name__ == '__main__':
    main()
