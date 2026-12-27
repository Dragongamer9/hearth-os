#!/usr/bin/env python3
"""Damages a drive's Btrfs in one of the ways that happen, on the build machine.   sudo damage.py PARTITION first|log|one-copy|newest|all-roots
What was done is printed; 1 when there was nothing to damage."""
import re
import subprocess
import sys

DEV, HOW = sys.argv[1:3]
run = lambda *a: subprocess.run(a, capture_output=True, text=True)
sup = run('btrfs', 'inspect-internal', 'dump-super', '-f', DEV).stdout
num = lambda k: int(re.search(r'^%s\s+(\d+)' % k, sup, re.M)[1])
NODE = num('nodesize')


def spots(logical):
    """Where a block is on the drive: twice, as everything Btrfs keeps for itself."""
    t = run('btrfs', 'inspect-internal', 'map-logical', '-l', str(logical), '-b', str(NODE), DEV)
    v = [int(x) for x in re.findall(r'physical (\d+)', t.stdout)]
    if not v:
        sys.exit('where is block %d? %s %s' % (logical, t.stdout, t.stderr))
    return v


def spoil(at, n):
    with open(DEV, 'r+b') as f:
        f.seek(at)
        f.write(b'\xa5' * n)


if HOW == 'first':
    spoil(0x10000, 4096)
    print('its first block')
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
