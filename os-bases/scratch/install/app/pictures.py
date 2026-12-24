#!/usr/bin/env python3
"""The installer's screens beside the approved page (ui/installer.html): each one drawn by both, the same size and with the
same drives and networks, the page on the left.   pictures.py PROGRAM OUT_DIR   (needs Xvfb, ImageMagick, playwright)"""
import json
import os
import subprocess
import sys
import time

from playwright.sync_api import sync_playwright

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '../../../..'))
os.makedirs(OUT, exist_ok=True)
G = 10 ** 9
DISKS = [
    {'dev': '/dev/nvme0n1', 'id': 'a', 'size': 1024209543168, 'model': 'Samsung SSD 980 PRO 1TB', 'tran': 'nvme', 'live': False, 'tooSmall': False, 'free': 300 * G, 'beside': True, 'windows': True,
     'systems': [{'kind': 'windows', 'name': 'Windows', 'part': '/dev/nvme0n1p3'}], 'parts': [{'dev': '/dev/nvme0n1p1', 'size': G // 10}, {'dev': '/dev/nvme0n1p3', 'size': 723 * G}, {'dev': '/dev/nvme0n1p4', 'size': 7 * G // 10}]},
    {'dev': '/dev/sda', 'id': 'b', 'size': 2000398934016, 'model': 'WD Blue SA510 2TB', 'tran': 'sata', 'live': False, 'tooSmall': False, 'free': 0, 'beside': False, 'windows': False,
     'systems': [{'kind': 'linux', 'name': 'SteamOS', 'part': '/dev/sda8'}], 'parts': [{'dev': '/dev/sda1', 'size': 6 * G // 100}, {'dev': '/dev/sda4', 'size': 54 * G // 10}, {'dev': '/dev/sda8', 'size': 1989 * G}]},
    {'dev': '/dev/sdb', 'id': 'c', 'size': 64023257088, 'model': 'SanDisk Ultra 64GB', 'tran': 'usb', 'live': False, 'tooSmall': True, 'free': 0, 'beside': False, 'windows': False, 'systems': [], 'parts': []}]
ANSWER = {'edition': 'scratch', 'offline': True, 'efi': True, 'secureBoot': False, 'disks': DISKS}
ENGINE = os.path.join(OUT, 'engine')
open(ENGINE, 'w').write("#!/bin/sh\ncat <<'J'\n%s\nJ\n" % json.dumps(ANSWER))
os.chmod(ENGINE, 0o755)

FILL = """S.full='Sam Smith';S.user='sam';S.host='sam-hearth';S.pw='correct';S.pw2='correct';S.disksInfo=%s;S.disks=S.disksInfo.disks;S.disk='/dev/nvme0n1';S.tz='America/Chicago';
S.wifi={available:true,on:true,ssid:null,bars:0};S.nets=[{ssid:'Casa Wifi 5G',bars:4,secure:true},{ssid:'Hearth Lab',bars:3,secure:true},{ssid:'Coffee Shop Guest',bars:2,secure:false}];""" % json.dumps(ANSWER)
PAIRED = "PADS.devs=[{name:'Xbox Wireless Controller',state:'paired'}];padsRefresh();"
# the app's screen, its own words for it, and the page's
SCREENS = [
    ('welcome', [], "go('welcome');" + PAIRED),
    ('looks', [], "go('welcome');" + PAIRED + "pickerOpen()"),
    ('pairing', [], "go('welcome');PADS.devs=[{name:'Xbox Wireless Controller',state:'paired'},{name:'8BitDo Pro 2',state:'pairing'}];padsRefresh();"),
    ('pad-failed', [], "go('welcome');PADS.devs=[{name:'Xbox Wireless Controller',state:'failed'}];padsRefresh();"),
    ('turn-off', [], "go('welcome');" + PAIRED + "act({dataset:{act:'poweroff'}})"),
    ('wifi', [], "go('wifi')"),
    ('wifi-password', [], "go('wifi');pickNet('Casa Wifi 5G');document.querySelector('#in-wifipw').value='12345678'"),
    ('drive', [], "go('drive')"),
    ('erase', [], "go('confirm')"),
    ('erase-free', [], None),
    ('you', [], "go('you')"),
    ('keyboard', [], "go('you');oskOpen(document.querySelector('[data-field=full]'))"),
    ('time', [], "go('time')"),
    ('time-all', [], "go('time');S.tzAll=true;render()"),
    ('review', [], "S.wifi.ssid='Casa Wifi 5G';" + PAIRED + "go('review')"),
    ('review-free', [], None),
    ('install', [], "S.inst={state:'running',pct:42,stage:'download',text:'Copying Hearth OS'};go('install')"),
    ('done', [], "go('done')"),
    ('failed', [], "S.error=\"That drive isn't the one you picked any more (was something plugged in or taken out?). Nothing was changed: pick it again.\";go('failed')"),
]
LOOKS = [('welcome-%s%s' % (l, '-light' if light else ''), 'welcome', ['--look', l] + (['--light'] if light else []), "S.look='%s';S.mode='%s';applyLook();go('welcome');%s" % (l, 'light' if light else 'dark', PAIRED))
         for l, light in [('hearth', True), ('steam', False), ('gaming', False), ('zen', False), ('glass', False), ('synthwave', False), ('cabin', False), ('console', False)]]
JOBS = [(n, n, more, js) for n, more, js in SCREENS] + LOOKS
# the same screens as somebody with only a finger, a controller or a mouse sees them (the page has no words of its own for a mouse)
HANDS = [('%s-%s' % (n, using), n, ['--using', using], "S.input='%s';%s" % (theirs, dict((s[0], s[2]) for s in SCREENS)[n]))
         for using, theirs in [('finger', 'touch'), ('pad', 'pad'), ('mouse', 'keys')] for n in ('drive', 'erase', 'you', 'keyboard', 'time-all', 'wifi-password')]
#        name, screen in real dots, and how big things are drawn
SIZES = [('1280x800', 1280, 800, 1.0), ('1366x768', 1366, 768, 1.0), ('1920x1080', 1920, 1080, 1.0), ('1920x1080-150', 1920, 1080, 1.5)]


def app(name, screen, more, w, h, scale):
    run = os.path.join(OUT, 'run')
    os.makedirs(run, exist_ok=True)
    env = dict(os.environ, HEARTH_INSTALL=ENGINE, XDG_RUNTIME_DIR=run, HOME=run, ICED_BACKEND='tiny-skia', WINIT_X11_SCALE_FACTOR=str(scale), TZ='America/Chicago')
    env.pop('WAYLAND_DISPLAY', None)
    log = open(os.path.join(OUT, 'app.log'), 'a')
    x = subprocess.Popen(['Xvfb', ':77', '-screen', '0', '%dx%dx24' % (w, h), '-nolisten', 'tcp'], stderr=subprocess.DEVNULL)
    time.sleep(0.8)
    env['DISPLAY'] = ':77'
    # a window manager, as on the stick: it's what makes the installer fill the screen
    m = subprocess.Popen(['openbox', '--sm-disable'], env=env, stdout=log, stderr=log)
    time.sleep(0.5)
    p = subprocess.Popen([PROGRAM, '--show', screen] + more, env=env, stdout=log, stderr=log)
    time.sleep(2.6)
    ok = p.poll() is None and subprocess.run(['import', '-window', 'root', name], env=env).returncode == 0
    p.terminate(); p.wait(); m.terminate(); m.wait(); x.terminate(); x.wait()
    return ok


def fills(name, w, h):
    """The installer reaches every edge: no black of an empty screen beside it (its own darkest colour isn't black)."""
    spots = [(2, 2), (w - 3, 6), (2, h - 3), (w - 3, h - 3), (w - 3, h // 2), (w // 2, h - 3)]
    t = subprocess.run(['convert', name, '-format', ' '.join('%%[pixel:p{%d,%d}]' % s for s in spots), 'info:'], capture_output=True, text=True).stdout
    return not any(k in t.replace('srgb', '').split() for k in ('black', '(0,0,0)')) and t.strip() != ''


bad = []
with sync_playwright() as pw:
    b = pw.chromium.launch()
    for size, w, h, scale in SIZES:
        for name, screen, more, js in ({'1280x800': JOBS, '1366x768': JOBS[:len(SCREENS)] + HANDS}.get(size, JOBS[:len(SCREENS)])):
            mine, theirs, both = (os.path.join(OUT, '%s-%s.png' % (name, x)) for x in ('app', 'page', size))
            if not app(mine, screen, more, w, h, scale):
                bad.append('%s at %s' % (name, size))
                continue
            if not fills(mine, w, h):
                bad.append('%s at %s (it does not fill the screen)' % (name, size))
            if js:
                c = b.new_context(viewport={'width': round(w / scale), 'height': round(h / scale)}, device_scale_factor=scale, timezone_id='America/Chicago')
                p = c.new_page()
                p.goto('file://' + os.path.join(ROOT, 'ui/installer.html'))
                p.wait_for_timeout(1900)
                p.evaluate(FILL + js)
                p.wait_for_timeout(700)
                p.screenshot(path=theirs)
                c.close()
            else:
                subprocess.run(['convert', '-size', '%dx%d' % (w, h), 'xc:#202020', '-fill', 'white', '-pointsize', '34', '-gravity', 'center', '-annotate', '0', 'Not on the approved page:\nadded for this system', theirs])
            subprocess.run(['convert', theirs, '(', '-size', '12x%d' % h, 'xc:white', ')', mine, '+append', both], check=True)
            os.remove(mine), os.remove(theirs)
print('pictures: %d%s' % (len([f for f in os.listdir(OUT) if f.endswith('.png')]), ', not made: ' + ', '.join(bad) if bad else ''))
sys.exit(1 if bad else 0)
