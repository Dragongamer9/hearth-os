#!/usr/bin/env python3
"""A copy for the Store has Brackhorn's words beside Hearth's, and what's there for Hearth OS on Debian is as it was (brand-part.py).   test_brand_part.py"""
import filecmp
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, '../..'))
desk = os.path.join(REPO, 'hosts/linux/desktop')
if 'Hearth' not in open(os.path.join(desk, 'shell/SigninSplash.qml'), encoding='utf-8').read():
    sys.exit('run it before brand.py: these sources have the other words already')
with tempfile.TemporaryDirectory() as d:
    for x in ('shell', 'theme', 'sounds'):
        shutil.copytree(os.path.join(desk, x), os.path.join(d, x), ignore=shutil.ignore_patterns('__pycache__'))
    os.makedirs(d + '/share/applications')
    shutil.copy(os.path.join(REPO, 'os/system_files/usr/share/applications/hearth-bottles.desktop'), d + '/share/applications/')
    open(d + '/program', 'wb').write(b'\x7fELF Hearth OS')
    subprocess.run([sys.executable, '-B', os.path.join(HERE, 'brand-part.py'), d], check=True)
    for x in ('shell', 'theme', 'sounds'):
        for top, _, names in os.walk(os.path.join(d, x)):
            for n in names:
                p = os.path.join(top, n)
                assert filecmp.cmp(p, os.path.join(desk, os.path.relpath(p, d)), shallow=False), 'changed: ' + p
    got = {os.path.relpath(os.path.join(t, n), d + '/brackhorn') for t, _, names in os.walk(d + '/brackhorn') for n in names}
    assert 'program' not in got and all(os.path.isfile(os.path.join(d, g)) for g in got), got
    for f in ('shell/SigninSplash.qml', 'shell/RadialMenu.qml', 'theme/palettes.json', 'share/applications/hearth-bottles.desktop'):
        assert f in got, f
        assert 'Brackhorn' in open(os.path.join(d, 'brackhorn', f), encoding='utf-8').read(), f
    assert os.access(d + '/brackhorn/shell/hearth-overlay', os.X_OK)
    print('a copy for the Store: %d files have Brackhorn\'s words beside them, the others are as they were' % len(got))
