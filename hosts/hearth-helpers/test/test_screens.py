"""hearth-screens on Firebox and labwc, both ways, with a stand-in wlr-randr that has real screens' lists and does as it's told."""
import copy
import json
import os
import unittest

from pair import Pair

WLR = '''#!/usr/bin/python3
import json, os, sys
home = os.environ['HOME']
a = sys.argv[1:]
with open(home + '/asked', 'a') as f:
    f.write('wlr-randr ' + ' '.join(a) + '\\n')
with open(home + '/screens.json') as f:
    d = json.load(f)
if a == ['--json']:
    print(json.dumps(d['screens']))
    sys.exit()
o = None
i = 0
while i < len(a):
    k, v = a[i], a[i + 1] if i + 1 < len(a) else ''
    i += 1 if k in ('--on', '--off') else 2
    if k == '--output':
        o = next(s for s in d['screens'] if s['name'] == v)
    elif k in ('--on', '--off'):
        o['enabled'] = k == '--on'
    elif k == '--mode':
        if d.get('no_modes'):
            print('log: x\\nfailed to apply configuration', file=sys.stderr)
            sys.exit(1)
        if not d.get('stubborn'):
            for m in o['modes']:
                m['current'] = '%dx%d@%.3fHz' % (m['width'], m['height'], m['refresh']) == v
    elif k == '--scale':
        o['scale'] = float(v)
    elif k == '--pos':
        o['position'] = dict(zip('xy', map(int, v.split(','))))
    elif k == '--transform':
        o['transform'] = v
with open(home + '/screens.json', 'w') as f:
    json.dump(d, f)
'''


def screen(name, model='', serial='', on=True, x=0, mm=600, modes=((1920, 1080, 60.0), (1920, 1080, 143.98), (1280, 720, 59.94)), now=0, scale=1.0, **more):
    s = {'name': name, 'description': '%s %s' % (model, serial), 'make': 'M', 'model': model, 'serial': serial, 'physical_size': {'width': mm, 'height': mm * 9 // 16}, 'enabled': on,
         'modes': [{'width': w, 'height': h, 'refresh': r, 'preferred': i == 0, 'current': on and i == now} for i, (w, h, r) in enumerate(modes)]}
    if on:
        s.update(position={'x': x, 'y': 0}, transform='normal', scale=scale, adaptive_sync=False)
    s.update(more)
    return s


TV = screen('HDMI-A-1', 'LG TV', '01', modes=((3840, 2160, 60.0), (3840, 2160, 119.88), (1920, 1080, 60.0)), mm=1430)
DESK = screen('DP-1', 'G27', 'AB', x=3840)
LCD = screen('DP-3', 'NAUTILUS LCD', '9', x=5760, mm=60, modes=((640, 480, 60.0),))
HANDHELD = screen('eDP-1', 'TL070', '', mm=155)
SETS = {'one': [DESK], 'handheld': [HANDHELD], 'handheld and tv': [HANDHELD, TV], 'his pc': [LCD, TV, DESK], 'only a cooler': [LCD], 'one off': [TV, screen('DP-1', 'G27', 'AB', on=False)], 'none': [],
        'turned': [dict(HANDHELD, transform='270', scale=1.5)]}
CONF = '.config/nimbus/'


class Screens(Pair):
    program = 'hearth-screens'
    TOOLS = {'wlr-randr': WLR, 'xrandr': '#!/bin/sh\necho "xrandr $DISPLAY $@" >> "$HOME/asked"\n', 'grim': '#!/bin/sh\necho "grim $@" >> "$HOME/asked"\necho picture\nexit 0\n'}

    def ask(self, *a, screens='his pc', files=None, env=None, tools=None, state=None, **kw):
        a = [x if isinstance(x, str) else json.dumps(x) for x in a]
        f = {'screens.json': json.dumps(dict({'screens': copy.deepcopy(SETS[screens])}, **(state or {})))}
        f.update({(CONF + k if '/' not in k else k): v if isinstance(v, str) else json.dumps(v) for k, v in (files or {}).items()})
        return self.same(*a, env=dict({'HEARTH_WM': 'labwc', 'XDG_CONFIG_DIRS': '~/xdg', 'HEARTH_SCREENS_IIO': '~/iio', 'HEARTH_SCREENS_SENSOR_BUS': 'session'}, **(env or {})), files=f,
                         tools=dict(self.TOOLS, **(tools or {})), **kw)

    def test_reading(self):
        for s in SETS:
            for a in ('get', 'info'):
                self.ask(a, screens=s)
        for saved in ({'main': {'name': 'DP-1', 'model': 'G27', 'serial': 'other'}}, {'main': {'name': 'DP-3'}}, {'main': {'name': 'x', 'model': 'LG TV'}}, {'gamesScreen': {'name': 'DP-1', 'model': 'G27', 'serial': 'AB'}},
                      {'gamesScreen': {'name': 'gone'}}, {'tearing': False, 'desktopsMainOnly': True, 'autoBrightness': True, 'autoBrightnessOffset': 99.5, 'reconnectRestore': False}, '{broken', '[]'):
            self.ask('info', files={'screens.json': saved})
        self.ask('info', files={'.config/kdeglobals': '[KScreen]\nXwaylandClientsScale=false\n', 'xdg/kwinrc': '[EdgeBarrier]\nEdgeBarrier=40\n', '.config/kwinrc': '[Compositing]\nAllowTearing=false\n[EdgeBarrier]\nCornerBarrier=false\n',
                                '.local/share/nimbus/desktop.json': '{"nightLight": true, "nightTemp": 3000, "other": 1}', 'run/hearth-autobright.json': '{"paused": true, "lux": 12.5}'})
        self.ask('get', tools={'wlr-randr': '#!/bin/sh\nexit 1\n'})
        self.ask('light', files={'iio/iio:device0/in_illuminance_raw': '40\n', 'iio/iio:device0/in_illuminance_scale': '0.5\n'})
        self.ask('info', files={'iio/iio:device1/in_illuminance_input': '7\n'})
        self.ask('light')

    def test_changing_and_keeping(self):
        o = lambda **s: {'outputs': {k.replace('_', '-'): v for k, v in s.items()}}
        for ch in (o(DP_1={'mode': {'w': 1920, 'h': 1080, 'r': 144}}), o(DP_1={'mode': {'w': 1920, 'h': 1080, 'r': 0}, 'scale': 1.25, 'pos': {'x': -5, 'y': 100}, 'rotation': 'left'}), o(DP_1={'enabled': False}),
                   o(DP_1={'enabled': False}, HDMI_A_1={'enabled': False}, DP_3={'enabled': False}), o(DP_1={'mode': {'w': 800, 'h': 600, 'r': 60}}), o(gone={'scale': 1}), o(DP_1={'hdr': True}), o(DP_1={'enabled': True, 'scale': 1.3333}),
                   {'tearing': True}, {}, o(DP_1={'enabled': False}, HDMI_A_1={'scale': 2})):
            for cmd in ('apply', 'set'):
                for more in ({}, {'stubborn': True}, {'no_modes': True}):
                    with self.subTest(cmd, ch=ch, more=more):
                        self.ask(cmd, ch, state=more)
        old = {'screens.json': {'outputs': {'DP-1': {'hdr': True, 'scale': 2}, 'other': {'scale': 3}}, 'mine': 1, 'main': {'name': 'DP-1'}},
               'display.sh': "#!/bin/sh\nwlr-randr --output 'DP-1' --on --scale 2\nwlr-randr --output 'other' --off\n# mine\n"}
        r = self.ask('set', o(DP_1={'scale': 1.25}), files=old)
        self.assertEqual(json.loads(r['files'][CONF + 'screens.json'][2])['outputs']['DP-1']['hdr'], True)
        self.assertIn("wlr-randr --output 'other' --off\n", r['files'][CONF + 'display.sh'][2])
        self.assertEqual(r['files'][CONF + 'display.sh'][1], '0o755')
        for n in (['DP-1'], ['DP-1', 'HDMI-A-1', 'gone'], [], 'DP-1'):
            self.ask('keep', n, files=old)
        self.ask('set', '{')
        self.ask('set', env={'HEARTH_INPUT': json.dumps(o(DP_1={'scale': 1.5}))})

    def test_a_display_sh_changed_by_something_else(self):
        def newer(home):
            p = os.path.join(home, CONF, 'display.sh')
            os.utime(p, (os.stat(p).st_atime, os.stat(p).st_mtime + 100))
        sh = 'wlr-randr --output "DP-1" --mode 1920x1080@143.980Hz --scale 1.5 --pos -1,5 --transform 90\nwlr-randr --output HDMI-A-1 --on --mode 1x --scale x --nope --off\nwlr-randr --output \'open\n'
        for setup in (None, newer):
            self.ask('info', files={'display.sh': sh, 'screens.json': {'outputs': {'DP-1': {'scale': 1, 'hdr': True}}}}, setup=setup)
        self.ask('info', files={'display.sh': sh})
        self.ask('restore', files={'display.sh': sh})

    def test_starting(self):
        s = lambda **e: {'screens.json': {'outputs': {k.replace('_', '-'): v for k, v in e.items()}}}
        saves = {'nothing': {}, 'settings': s(DP_1={'enabled': True, 'mode': {'w': 1920, 'h': 1080, 'r': 143.98}, 'scale': 1.25, 'pos': {'x': 0, 'y': 0}, 'rotation': 'normal'}, HDMI_A_1={'rotation': 'inverted'}),
                 'a mode it has not': s(DP_1={'mode': {'w': 5, 'h': 5, 'r': 5}, 'scale': 1.5}), 'all off': s(DP_1={'enabled': False}, HDMI_A_1={'enabled': False}, eDP_1={'enabled': False}), 'cooler on': s(DP_3={'enabled': True}),
                 'cooler app': {'cooler-screen.json': {'on': True}}, 'the same': s(DP_1={'enabled': True, 'mode': {'w': 1920, 'h': 1080, 'r': 60}, 'scale': 1, 'pos': {'x': 3840, 'y': 0}}), 'one off': s(HDMI_A_1={'enabled': False})}
        for n, files in saves.items():
            for live in SETS:
                for a in (('restore',), ('restore', 'reconnect')):
                    with self.subTest(n, live=live, a=a):
                        self.ask(*a, screens=live, files=files)
        self.ask('restore', files=saves['settings'], state={'no_modes': True})
        self.ask('restore', files=saves['settings'], state={'stubborn': True})
        r = self.ask('restore', files=saves['all off'], screens='one')
        self.assertNotIn('--off', r['files']['asked'][2])
        for live in SETS:
            self.ask('autoscale', screens=live)

    def test_main_games_and_super_p(self):
        for n in ('DP-1', 'HDMI-A-1', 'DP-3', 'gone', ''):
            self.ask('main', n)
            self.ask('games', n)
        self.ask('games', 'auto', files={'screens.json': {'gamesScreen': {'name': 'DP-1'}}})
        self.ask('xprimary', env={'DISPLAY': ':5'})
        self.ask('xprimary', screens='only a cooler')
        for live in SETS:
            for m in ('main', 'other', 'extend', 'mirror', 'x', ''):
                self.ask('plan', m, screens=live)

    def test_the_rest(self):
        for o in ({'autoBrightness': True}, {'autoBrightness': False, 'autoBrightnessOffset': -99}, {'reconnectRestore': False}, {'x11Scale': True}, {'barrier': {}}, {'desktopsMainOnly': True}, {}):
            self.ask('option', o)
        self.ask('option', {'autoBrightness': True}, files={'iio/iio:device0/in_illuminance_input': '7\n'})
        self.ask('night')
        self.ask('night', '{"nightLight": true}')
        self.ask('ddc')
        self.ask('ddc-set', 'DP-1', '50')
        self.ask('nope')
        self.ask('shot', '-g', '0,0 5x5', '-')
        for a in (('screen',), ('screen', '--screen', '2', '--pointer'), ('screen', '--screen', 'DP-1'), ('screen', '--screen', '9'), ('screen', '--screen', 'x'), ('screen', '--screen', '0'), ('all',), ('window',),
                  ('window', '--geometry', '1,2,3,4'), ('area',), ('area', '--geometry', '-1, 2,3,4'), ('area', '--geometry', '1,2,0,4'), ('area', '--geometry', 'x'), ('nope',), ('all', '--what')):
            self.ask('grab', *a, '--out', '~/p.png')
        self.ask('grab', 'all')
        self.ask('grab')

    def test_kwin_stays_with_python(self):
        """HEARTH_WM=kwin (retired): the same answer as the Python one, because it is the Python one."""
        self.ask('get', env={'HEARTH_WM': 'kwin'}, tools={'kscreen-doctor': '#!/bin/sh\nexit 1\n'})


if __name__ == '__main__':
    unittest.main()
