#!/usr/bin/env python3
"""Damages a drive's Btrfs in one of the ways that happen, on the build machine.   sudo damage.py PARTITION first|first-old-ext4|log|one-copy|newest|all-roots
What was done is printed; 1 when there was nothing to damage."""
import os
import re
import subprocess
import sys
import tempfile

DEV, HOW = sys.argv[1:3]
run = lambda *a: subprocess.run(a, capture_output=True, text=True)
sup = run('btrfs', 'inspect-internal', 'dump-super', '-f', DEV).stdout
num = lambda k: int(re.search(r'^%s\s+(\d+)' % k, sup, re.M)[1])
NODE = num('nodesize')
MAP = []


def pieces():
    """Its own map: (where a piece begins for Btrfs, how long it is, where its copies are on the drive)."""
    t = run('btrfs', 'inspect-internal', 'dump-tree', '-t', 'chunk', DEV).stdout
    for p in re.split(r'\n(?=\s*item \d+ key)', t):
        k = re.search(r'CHUNK_ITEM (\d+)\)', p)
        if k:
            yield int(k[1]), int(re.search(r'length (\d+)', p)[1]), [int(x) for x in re.findall(r'stripe \d+ devid \d+ offset (\d+)', p)]


def spots(logical):
    """Where a block is on the drive: twice, as everything Btrfs keeps for itself."""
    for at, n, copies in MAP:
        if at <= logical < at + n:
            return [c + logical - at for c in copies]
    sys.exit('block %d isn\'t in its map of %d pieces' % (logical, len(MAP)))


def spoil(at, n):
    with open(DEV, 'r+b') as f:
        f.seek(at)
        f.write(b'\xa5' * n)


MAP += pieces()
if HOW == 'first':
    spoil(0x10000, 4096)
    print('its first block')
elif HOW == 'first-old-ext4':
    # In front of its first block Btrfs leaves 64 KiB alone: what an ext4 from before left there still says "ext4", whole.
    with tempfile.TemporaryDirectory() as d:
        old = d + '/old'
        with open(old, 'wb') as f:
            f.truncate(os.path.getsize(DEV) or int(run('blockdev', '--getsize64', DEV).stdout))
        subprocess.run(['mke2fs', '-q', '-F', '-t', 'ext4', '-E', 'lazy_itable_init=1,lazy_journal_init=1', old], check=True)
        with open(old, 'rb') as f, open(DEV, 'r+b') as to:
            to.write(f.read(0x10000))
    spoil(0x10000, 4096)
    if b'ext4' not in subprocess.run(['blkid', '-p', '-o', 'value', '-s', 'TYPE', DEV], capture_output=True).stdout:
        sys.exit('the old ext4 in front of it is not seen as one')
    print('its first block, with an old ext4 in front of it')
elif HOW == 'log':
    if not num('log_root'):
        sys.exit('there is no log to damage')
    for at in spots(num('log_root')):
        spoil(at, NODE)
    print('its log, both copies')
elif HOW == 'one-copy':
    at = spots(num('root'))
    if len(at) < 2:
        sys.exit('its records are there only once')
    spoil(at[0], NODE)
    print('one of two copies of its newest records')
else:
    roots = {num('root')}
    if HOW == 'all-roots':
        roots |= {int(x) for x in re.findall(r'backup_tree_root:\s+(\d+)', sup)}
    for r in roots:
        for at in spots(r):
            spoil(at, NODE)
    print('%d of its top records, both copies' % len(roots))
