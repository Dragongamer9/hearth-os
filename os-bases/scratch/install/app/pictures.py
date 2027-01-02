#!/usr/bin/env python3
"""A picture of each of the installer's screens, with a pretend PC's drives (nothing is installed), at the sizes and scales people have.
  pictures.py PROGRAM OUT_DIR   (needs Xvfb, openbox, ImageMagick)"""
import json
import os
import subprocess
import sys
import time

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
os.makedirs(OUT, exist_ok=True)
G = 10 ** 9
# the board's own two drives, and one that's too small
DISKS = [
    {'dev': '/dev/nvme0n1', 'id': 'a', 'size': 2000 * G, 'model': 'Samsung 990 Pro', 'tran': 'nvme', 'live': False, 'tooSmall': False, 'free': 840 * G, 'beside': True, 'windows': True,
     'systems': [{'kind': 'windows', 'name': 'Windows 11', 'part': '/dev/nvme0n1p3'}], 'parts': [{'dev': '/dev/nvme0n1p1', 'size': G // 10}, {'dev': '/dev/nvme0n1p3', 'size': 920 * G}, {'dev': '/dev/nvme0n1p4', 'size': 240 * G}]},
    {'dev': '/dev/nvme1n1', 'id': 'b', 'size': 1000 * G, 'model': 'WD Black SN850X', 'tran': 'nvme', 'live': False, 'tooSmall': False, 'free': 1000 * G, 'beside': False, 'windows': False, 'systems': [], 'parts': []}]
SMALL = {'dev': '/dev/sdb', 'id': 'c', 'size': 16 * G, 'model': 'SanDisk Ultra', 'tran': 'usb', 'live': False, 'tooSmall': True, 'free': 0, 'beside': False, 'windows': False, 'systems': [], 'parts': []}
ENGINE = os.path.join(OUT, 'engine')
SCREENS = ['welcome', 'wifi', 'wifi-password', 'drive', 'erase', 'you', 'you-more', 'keyboard', 'make', 'time', 'review', 'install', 'done', 'failed', 'turn-off', 'keys', 'access', 'sound', 'look', 'look-sure', 'step', 'step-done', 'step-failed']
JOBS = [(s, s, []) for s in SCREENS] + [('%s-light' % s, s, ['--light']) for s in ('welcome', 'drive', 'you', 'make', 'review', 'install', 'sound', 'look')] + [('%s-big' % s, s, ['--big']) for s in ('welcome', 'drive', 'you', 'make')]
JOBS += [('%s-%s' % (s, u), s, ['--using', u]) for u in ('pad', 'finger') for s in ('erase', 'keyboard')]
#        name, screen in real dots, and how big things are drawn
SIZES = [('1920x1080', 1920, 1080, 1.0), ('1280x800', 1280, 800, 1.0), ('1366x768', 1366, 768, 1.0), ('1920x1080-150', 1920, 1080, 1.5), ('1920x1080-200', 1920, 1080, 2.0), ('3840x2160-200', 3840, 2160, 2.0), ('800x1280', 800, 1280, 1.0)]


def engine(disks):
    open(ENGINE, 'w').write("#!/bin/sh\ncat <<'J'\n%s\nJ\n" % json.dumps({'edition': 'scratch', 'offline': True, 'efi': True, 'secureBoot': False, 'disks': disks}))
    os.chmod(ENGINE, 0o755)


def app(name, screen, more, env, log):
    p = subprocess.Popen([PROGRAM, '--show', screen] + more, env=env, stdout=log, stderr=log)
    time.sleep(2.8)
    ok = p.poll() is None and subprocess.run(['import', '-window', 'root', name], env=env).returncode == 0
    p.terminate()
    p.wait()
    return ok


def fills(name, w, h):
    """The installer reaches every edge: no black of an empty screen beside it."""
    spots = [(2, 2), (w - 3, 6), (2, h - 3), (w - 3, h - 3), (w - 3, h // 2), (w // 2, h - 3)]
    t = subprocess.run(['convert', name, '-format', ' '.join('%%[pixel:p{%d,%d}]' % s for s in spots), 'info:'], capture_output=True, text=True).stdout
    return not any(k in t.replace('srgb', '').split() for k in ('black', '(0,0,0)')) and t.strip() != ''


bad = []
run = os.path.join(OUT, 'run')
os.makedirs(run, exist_ok=True)
log = open(os.path.join(OUT, 'app.log'), 'a')
for size, w, h, scale in SIZES:
    env = dict(os.environ, HEARTH_INSTALL=ENGINE, XDG_RUNTIME_DIR=run, HOME=run, ICED_BACKEND='tiny-skia', WINIT_X11_SCALE_FACTOR=str(scale), TZ='America/Chicago', DISPLAY=':77')
    env.pop('WAYLAND_DISPLAY', None)
    x = subprocess.Popen(['Xvfb', ':77', '-screen', '0', '%dx%dx24' % (w, h), '-nolisten', 'tcp'], stderr=subprocess.DEVNULL)
    time.sleep(1)
    m = subprocess.Popen(['openbox', '--sm-disable'], env=env, stdout=log, stderr=log)     # it's what makes the installer fill the screen
    time.sleep(0.6)
    jobs = JOBS if size == '1920x1080' else [j for j in JOBS if j[0] in SCREENS]
    for name, screen, more in jobs:
        engine(DISKS + ([SMALL] if size != '1920x1080' else []))
        out = os.path.join(OUT, '%s-%s.png' % (name, size))
        if not app(out, screen, more, env, log):
            bad.append('%s at %s' % (name, size))
        elif not fills(out, w, h):
            bad.append('%s at %s (it does not fill the screen)' % (name, size))
    for p in (m, x):
        p.terminate()
        p.wait()
print('pictures: %d%s' % (len([f for f in os.listdir(OUT) if f.endswith('.png')]), ', not made: ' + ', '.join(bad) if bad else ''))
sys.exit(1 if bad else 0)
