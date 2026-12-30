#!/usr/bin/env python3
"""The look at Hearth OS on Debian before it moves, beside its approved board (docs/mockups/move-from-debian): the same
example PC in both, the board on the left.   pictures-look.py PROGRAM OUT_DIR   (needs Xvfb, openbox, ImageMagick)"""
import os
import subprocess
import sys
import time

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../..'))
BOARDS = os.path.join(ROOT, 'docs/mockups/move-from-debian')
run = os.path.join(OUT, 'run')
os.makedirs(run, exist_ok=True)
SCREENS = [('look', '2-the-look'), ('look-server', '2b-the-look-home-server'), ('look-leave', None), ('look-there', None), ('look-sure', None), ('beside', None), ('beside-done', None)]
SIZES = [('100', 1920, 1080, 1.0), ('150', 1920, 1080, 1.5), ('200', 1920, 1080, 2.0), ('1280x800', 1280, 800, 1.0)]
bad = []
for size, w, h, scale in SIZES:
    env = dict(os.environ, XDG_RUNTIME_DIR=run, HOME=run, ICED_BACKEND='tiny-skia', WINIT_X11_SCALE_FACTOR=str(scale), DISPLAY=':77')
    env.pop('WAYLAND_DISPLAY', None)
    log = open(os.path.join(OUT, 'app.log'), 'a')
    x = subprocess.Popen(['Xvfb', ':77', '-screen', '0', '%dx%dx24' % (w, h), '-nolisten', 'tcp'], stderr=subprocess.DEVNULL)
    time.sleep(1)
    m = subprocess.Popen(['openbox', '--sm-disable'], env=env, stdout=log, stderr=log)
    time.sleep(0.5)
    for screen, board in SCREENS:
        out = os.path.join(OUT, '%s-%s.png' % (board or 'app-' + screen, size))
        p = subprocess.Popen([PROGRAM, '--show', screen], env=env, stdout=log, stderr=log)
        time.sleep(3)
        if p.poll() is not None or subprocess.run(['import', '-window', 'root', out], env=env).returncode:
            bad.append('%s at %s' % (screen, size))
        p.kill(); p.wait()
        if board and os.path.exists(out) and size in ('100', '150'):
            subprocess.run(['convert', '(', os.path.join(BOARDS, board + '.png'), '-resize', 'x%d' % h, ')', '(', '-size', '12x%d' % h, 'xc:white', ')', out, '+append', os.path.join(OUT, '%s-beside-%s.png' % (board, size))], check=True)
    m.kill(); m.wait(); x.terminate(); x.wait()
if bad:
    print('::error title=pictures::not made: %s' % ', '.join(bad))
    sys.exit(1)
