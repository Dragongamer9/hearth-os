#!/usr/bin/env python3
"""Every page, at the sizes and scales people have, beside its approved board (docs/mockups/update-from-hearth).   pictures.py PROGRAM OUT   (Xvfb, openbox, ImageMagick)"""
import os, subprocess, sys, time
program, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]); os.makedirs(out + '/run', exist_ok=True)
boards = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../../docs/mockups/update-from-hearth')
PAGES = {'offer': '100-update-offer', 'check': '101-update-check', 'secure-boot': '102-update-secure-boot', 'getting': '103-update-downloading', 'ready': '104-update-restart', 'after': '106-update-back-on-hearth', 'looking': None, 'stays': None, 'not': None, 'going': None, 'after-failed': None, 'after-there': None, 'wrong': None}
bad = []
for size, w, h, k in (('100', 1920, 1080, 1.0), ('150', 1920, 1080, 1.5), ('200', 1920, 1080, 2.0), ('handheld', 1280, 800, 1.0)):
    env = dict(os.environ, DISPLAY=':78', XDG_RUNTIME_DIR=out + '/run', HOME=out + '/run', ICED_BACKEND='tiny-skia', WINIT_X11_SCALE_FACTOR=str(k)); env.pop('WAYLAND_DISPLAY', None)
    log = open(out + '/app.log', 'a')
    x = subprocess.Popen(['Xvfb', ':78', '-screen', '0', f'{w}x{h}x24', '-nolisten', 'tcp'], stderr=subprocess.DEVNULL); time.sleep(1)
    m = subprocess.Popen(['openbox', '--sm-disable'], env=env, stdout=log, stderr=log); time.sleep(0.5)
    for page, board in PAGES.items():
        f = f'{out}/{page}-{size}.png'; p = subprocess.Popen([program, '--show', page], env=env, stdout=log, stderr=log); time.sleep(2.5)
        if p.poll() is not None or subprocess.run(['import', '-window', 'root', f], env=env).returncode: bad.append(f'{page} at {size}')
        p.kill(); p.wait()
        if board and size == '100' and os.path.exists(f):
            subprocess.run(['convert', '(', f'{boards}/{board}.png', '-resize', 'x1080', ')', f, '+append', f'{out}/beside-{board}.png'], check=True)
    m.kill(); m.wait(); x.terminate(); x.wait()
if bad: print('not made: ' + ', '.join(bad)); sys.exit(1)
print('every page drawn')
