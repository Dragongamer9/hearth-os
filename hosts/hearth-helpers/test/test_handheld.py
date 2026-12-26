"""hearth-hhd, hearth-controller and hearth-power, both ways, against a stand-in Handheld Daemon (its real API over a socket or its
port, with the Ally, Legion Go and Legion Go S as the old tests have them) and stand-ins for the system's power services."""
import copy
import http.server
import json
import os
import socket
import socketserver
import sys
import threading
import unittest

from pair import ROOT, Pair

sys.path.insert(0, os.path.join(ROOT, 'hosts', 'linux', 'test'))
import test_hearth_hhd as old           # noqa: E402

DEVICES = {'ally': (old.STATE, old.SETTINGS), 'go s': (old.GOS_STATE, old.GOS_SETTINGS), 'go': (old.GO_STATE, old.GO_SETTINGS)}
# One of every kind of setting, and what must stay hidden.
PAGE = ({'version': 'v4', 'hhd': {'settings': {'port': 5335, 'scale': 1.5, 'note': 'fine', 'nothing': '', 'list': [1, 'a'], 'secret': 1, 'odd': None, 'colour': {'red': 255, 'green': 8, 'blue': 0},
                                             'bad': {'red': 'x'}, 'theme': {'options': {'a': 'Theme A', 'b': {'title': 'B'}}, 'value': 'a'}, 'hz': 200, 'plain': 3, 'none': 5}},
         'gamemode': {'m': {'pick': {'mode': 'two', 'two': {'deep_one': True}}}}, 'empty': {'x': {}}},
        {'hhd': {'settings': {'type': 'container', 'title': 'Settings', 'children': {
            'inner': {'type': 'container', 'title': 'Inside', 'hint': 'A hint', 'children': {}},
            'port': {'type': 'int', 'title': 'Port', 'min': 1024, 'max': 49151, 'hint': None}, 'scale': {'type': 'float', 'smin': 0.5, 'smax': 3, 'unit': 'x', 'tags': ['advanced']},
            'plain': {'type': 'int'}, 'note': {'type': 'display', 'title': 'Note'}, 'nothing': {'type': 'display'}, 'list': {'type': 'display'}, 'secret': {'type': 'int', 'min': 0, 'max': 9, 'tags': ['hidden']},
            'odd': {'type': 'bool', 'title': '  '}, 'colour': {'type': 'color'}, 'bad': {'type': 'color'}, 'theme': {'type': 'custom', 'tags': ['dropdown']}, 'other': {'type': 'custom'},
            'hz': {'type': 'discrete', 'options': [100, 200, 'auto', 1.5], 'unit': 'Hz'}, 'go_now': {'type': 'action', 'title': 'Go'}, 'none': {'type': 'int', 'min': 0, 'max': 10, 'step': 2}}}},
         'gamemode': {'m': {'type': 'container', 'children': {'pick': {'type': 'mode', 'title': 'Pick', 'tags': ['expert'], 'modes': {
             'one': {'title': 'One'}, 'two': {'type': 'container', 'children': {'deep_one': {'type': 'bool'}}}, 'gone': {'title': 'Gone', 'tags': ['hide']}}}}}},
         'empty': {'x': {'type': 'container', 'children': {}}}, 'zz_more': {'y': {'type': 'action', 'title': 'Y'}}})


class Hhd:
    def __init__(self, home, st, sets, port=None, token=None, broken=None, stubborn=False):
        st = copy.deepcopy(st)
        asked = open(os.path.join(home, 'hhd-asked'), 'w')
        self.asked = asked

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def address_string(self):
                return 'x'

            def answer(self, code, v):
                b = b'' if v is None else v if isinstance(v, bytes) else json.dumps(v).encode()
                self.send_response(code)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(b)

            def do(self):
                n = int(self.headers.get('Content-Length') or 0)
                body = json.loads(self.rfile.read(n)) if n else None
                asked.write('%s %s %s\n' % (self.command, self.path, json.dumps(body)))
                asked.flush()
                if token and self.headers.get('Authorization') != 'Bearer ' + token:
                    return self.answer(401, b'who\nare you')
                if broken and broken in self.path:
                    return self.answer(500, b'it broke\nbadly') if not self.path.endswith('sections') else self.answer(200, b'{nope')
                p = self.path.split('?')[0]
                if self.command == 'POST' and not stubborn:
                    changes = body if p.endswith('/state') else {'tdp.unified.tdp.mode': 'custom', 'tdp.unified.tdp.custom.tdp': body['tdp']}
                    for k, v in changes.items():
                        d = st
                        *way, last = k.split('.')
                        for x in way:
                            d = d.setdefault(x, {})
                        d[last] = v
                self.answer(200, {'/api/v1/version': {'version': 5}, '/api/v1/settings': sets, '/api/v1/sections': {'sections': {'gamemode': 'Games', 'hhd': {'title': 'All settings'}, 'nope': 'No'}}}.get(p, st))
            do_GET = do_POST = do

        if port:
            class S(socketserver.ThreadingTCPServer):
                allow_reuse_address = True
            self.s = S(('127.0.0.1', port), H)
        else:
            self.s = socketserver.ThreadingUnixStreamServer(os.path.join(home, 'hhd.sock'), H)
        self.s.daemon_threads = True
        self.t = threading.Thread(target=self.s.serve_forever, kwargs={'poll_interval': 0.02}, daemon=True)
        self.t.start()

    def close(self):
        self.s.shutdown()
        self.s.server_close()
        self.asked.close()


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


class WithHhd(Pair):
    env = {'HEARTH_HHD_SOCKET': '~/hhd.sock', 'HEARTH_HHD_PORT': '1'}

    def ask(self, *a, device='ally', env=None, hhd=None, **kw):
        st, sets = DEVICES[device] if isinstance(device, str) else device
        return self.same(*a, env=dict(self.env, **(env or {})), setup=lambda home: Hhd(home, st, sets, **(hhd or {})).close, **kw)

    def said(self, r):
        return r['files']['hhd-asked'][2]


class HhdItself(WithHhd):
    program = 'hearth-hhd'

    def test_reading(self):
        for d in (*DEVICES, PAGE, ({}, {}), ({'controllers': {}, 'tdp': {'x': {}}}, {})):
            for a in (('status',), (), ('get',), ('get', 'controllers.rog_ally.imu', 'nope'), ('page',)):
                self.ask(*a, device=d)
        page = self.json(self.ask('page', device=PAGE))
        kinds = {i['kind'] for s in page['sections'] for i in s['items']}
        self.assertEqual(kinds, {'number', 'text', 'bool', 'color', 'choice', 'action'})
        self.assertNotIn('secret', json.dumps(page))
        self.assertEqual([s['title'] for s in page['sections']], ['Games', 'All settings', 'Zz More'])

    def test_not_there_or_not_well(self):
        for a in (('status',), ('get',), ('page',), ('set', 'x', 'true'), ('apply', 'a.b.c', '1')):
            self.same(*a, env=self.env)
            self.ask(*a, env={'HEARTH_SEAT': '2'})
            for broken in ('version', 'state', 'settings', 'sections'):
                self.ask(*a, hhd={'broken': broken})

    def test_over_its_port(self):
        """No socket: the local port, with the token it wrote."""
        port = free_port()
        for files, token in (({'.config/hhd/token': 'abc\n'}, 'abc'), ({}, 'abc'), ({}, None)):
            self.ask('status', env={'HEARTH_HHD_PORT': str(port)}, files=files, hhd={'port': port, 'token': token})

    def test_changing(self):
        k = 'controllers.rog_ally.'
        for a in ((k + 'imu', 'off'), (k + 'imu', 'x'), (k + 'controller_mode.uinput.paddles_as', 'steam_input'), (k + 'controller_mode.uinput.paddles_as', 'nope'),
                  (k + 'controller_mode.dualsense.paddles_as', 'touchpad'), ('tdp.unified.fan_full_speed', 'TRUE'), ('rgb.handheld.mode.mode', 'rainbow'), ('tdp.unified.tdp.mode', 'quiet'), ('x', '1')):
            self.ask('set', *a)
        self.assertIn('"controllers.rog_ally.imu": false', self.said(self.ask('set', k + 'imu', 'off')))
        s = 'hhd.settings.'
        for a in ((s + 'port', '6000'), (s + 'port', '6000.0'), (s + 'port', '6000.5'), (s + 'port', '1'), (s + 'port', '999999'), (s + 'port', '"x"'), (s + 'scale', '2'), (s + 'scale', 'true'), (s + 'odd', 'true'),
                  (s + 'odd', '1'), (s + 'go_now', 'true'), (s + 'go_now', 'false'), (s + 'theme', '"b"'), (s + 'theme', '"c"'), (s + 'hz', '100'), (s + 'hz', '"auto"'), (s + 'hz', '7'), (s + 'secret', '1'),
                  (s + 'inner', '1'), (s + 'other', '1'), (s + 'note', '"x"'), ('gamemode.m.pick.mode', '"one"'), ('gamemode.m.pick.mode', '"gone"'), ('gamemode.m.pick.mode', '1'),
                  ('gamemode.m.pick.two.deep_one', 'false'), ('gamemode.m.pick', '1'), ('a.b', '1'), ('x', '{')):
            self.ask('apply', *a, device=PAGE)
        self.ask('nope')
        self.ask('set', 'x')
        self.ask('status', 'x')


class Controller(WithHhd):
    program = 'hearth-controller'
    CONF = '.config/nimbus/controller.json'
    NO_IP = {'busctl': '#!/bin/sh\necho "Failed to introspect: nothing there" >&2\nexit 1\n'}

    def ask(self, *a, **kw):
        kw.setdefault('tools', self.NO_IP)
        return super().ask(*a, **kw)

    def test_on_each_device(self):
        for d in DEVICES:
            for a in (('status',), ('type', 'ds5'), ('type', 'ds5-edge'), ('type', 'xbox-elite'), ('type', 'xbox-series'), ('type', 'deck'), ('type', ''), ('type',), ('preset', 'nintendo'), ('preset', 'standard'),
                      ('apply',), ('reset',), ('set', 'South', 'East')):
                with self.subTest(device=d, a=a):
                    self.ask(*a, device=d)
                    self.ask(*a, device=d, files={self.CONF: '{"map": {"South": "East", "Guide": "none"}, "target": "ds5", "mine": 1}',
                                                  '.local/state/nimbus/hhd-controller.json': '{"rog_ally": "dualsense"}'})
        r = self.ask('type', 'ds5')
        self.assertIn('"controllers.rog_ally.controller_mode.mode": "dualsense"', self.said(r))
        self.assertEqual(json.loads(r['files']['.local/state/nimbus/hhd-controller.json'][2]), {'rog_ally': 'uinput'})
        self.assertTrue(self.json(self.ask('preset', 'nintendo'))['nintendo'])

    def test_damaged_and_odd_settings(self):
        for c in ('', '{"map"', '[]', '{"map": null, "target": null}', '{"map": {"South": "South"}, "target": "gone"}'):
            for a in (('status',), ('preset', 'standard'), ('type', 'ds5')):
                self.ask(*a, files={self.CONF: c, self.CONF + '.bak': '{"map": {}, "target": "deck"}'}, err=False)

    def test_nothing_runs_it(self):
        for a in (('status',), ('apply',), ('reset',), ('type', 'ds5'), ('type', 'x'), ('set', 'South', 'East'), ('set', 'South', ''), ('set', 'South'), ('set', 'x', 'East'), ('set', 'South', 'x'), ('preset', 'standard'),
                  ('preset', 'x'), ('nope',), ('set',), ('status', 'x')):
            self.same(*a, env=self.env, tools=self.NO_IP)
            self.ask(*a, hhd={'broken': 'state'})
        self.same('status', env=self.env, tools={'busctl': '#!/bin/sh\nexit 1\n'})

    def test_inputplumber_stays_with_python(self):
        """Where InputPlumber runs (not on Hearth OS now) the Python one does it all."""
        ip = '''#!/bin/sh
echo "$@" >> "$HOME/asked"
case "$*" in *tree*) printf '/org/x/CompositeDevice0\\n/org/x/other\\n' ;; *Name*) echo '{"data": "Pad"}' ;; *Capabilities*) echo '{"data": ["Gamepad:Button:South", "Gamepad:Button:LeftPaddle1"]}' ;; esac
'''
        for a in (('status',), ('set', 'LeftPaddle1', 'key:KeyEnter')):
            r = self.one(False, a, None, self.env, None, {'busctl': ip}, None, 30)[0], self.one(True, a, None, self.env, None, {'busctl': ip}, None, 30)[0]
            for x in r:                                  # the Rust one asked once whether it's there
                x['files'].pop('asked')
                x['files'].pop('run/hearth', None)
            self.assertEqual(*r)
            self.assertTrue(json.loads(r[1]['out'])['available'])


class Power(WithHhd):
    program = 'hearth-power'
    # busctl and powerprofilesctl over a small file of what each service has: name of the property → its value.
    BUSCTL = '''#!/usr/bin/python3
import json, os, sys
a = sys.argv[1:]
home = os.environ['HOME']
with open(home + '/asked', 'a') as f:
    f.write(' '.join(a) + '\\n')
bus = 'user' if '--user' in a else 'system'
with open(home + '/bus.json') as f:
    d = json.load(f)
a = [x for x in a if not x.startswith('--')]
if a[0] == 'list':
    if d.get('nolist'):
        sys.exit('no list')
    print('\\n'.join(n + ' 12 x' for n in d[bus]))
elif a[0] == 'tree':
    print('/org/shadowblip\\n  /org/shadowblip/Performance/GPU/card0\\n  /org/shadowblip/Performance/GPU/cardx')
elif a[0] in ('get-property', 'set-property', 'introspect'):
    svc = d[bus].get(a[1])
    if svc is None:
        sys.exit('no such service\\nreally')
    if a[0] == 'get-property':
        if a[4] not in svc:
            sys.exit('Unknown property')
        print(json.dumps({'type': 'x', 'data': svc[a[4]]}))
    elif a[0] == 'set-property' and not svc.get('stubborn'):
        svc[a[4]] = a[6] if a[5] == 's' else float(a[6]) if a[5] == 'd' else int(a[6])
        with open(home + '/bus.json', 'w') as f:
            json.dump(d, f)
'''
    SOM = {'PerformanceProfile': 'balanced', 'AvailablePerformanceProfiles': ['low-power', 'balanced', 'performance', 'custom'], 'TdpLimit': 15, 'TdpLimitMin': 3, 'TdpLimitMax': 30}
    PPD = {'ActiveProfile': 'balanced', 'Profiles': [{'Profile': {'type': 's', 'data': p}} for p in ('power-saver', 'balanced', 'performance')]}
    ALL = (('status',), ('mode', 'power-saver'), ('mode', 'performance'), ('tdp', '20'), ('tdp', '99'), ('tdp', '1'), ('tdp', '12.5'), ('restore',))

    def on(self, *a, user=None, system=None, files=None, hhd=None, tools=None, **kw):
        bus = dict({'user': user or {}, 'system': system or {}}, **kw)
        f = {'bus.json': json.dumps(bus), '.local/state/nimbus/tdp': '18\n', **(files or {})}
        t = {'busctl': self.BUSCTL, **(tools or {})}
        if hhd is None:
            return self.same(*a, env=self.env, files=f, tools=t)
        device, more = hhd
        return self.ask(*a, device=device, hhd=more, files=f, tools=t)

    def test_each_way(self):
        som, upower, hadess = 'com.steampowered.SteamOSManager1', 'org.freedesktop.UPower.PowerProfiles', 'net.hadess.PowerProfiles'
        ps = {'org.shadowblip.PowerStation': {'TDP': 14.6}}
        ways = {'nothing': {}, 'power-profiles': {'system': {upower: self.PPD}}, 'the older name': {'system': {hadess: self.PPD}}, 'odd profiles': {'system': {upower: {'ActiveProfile': 'x', 'Profiles': [{'Profile': {'data': 'x'}}]}}},
                'broken profiles': {'system': {upower: {'ActiveProfile': 'x'}, hadess: self.PPD}}, 'steamos': {'user': {som: self.SOM}}, 'steamos, stubborn': {'user': {som: dict(self.SOM, stubborn=True)}},
                'steamos without a limit': {'user': {som: dict(self.SOM, TdpLimitMax=0)}, 'system': ps}, 'steamos without modes': {'user': {som: dict(self.SOM, AvailablePerformanceProfiles=[])}, 'system': {upower: self.PPD}},
                'powerstation': {'system': ps}, 'powerstation, stubborn': {'system': {'org.shadowblip.PowerStation': {'TDP': 14.6, 'stubborn': True}}}, 'no list': {'nolist': True, 'system': {upower: self.PPD}}}
        for name, way in ways.items():
            for a in self.ALL:
                with self.subTest(name, a=a):
                    self.on(*a, **way)
        r = self.on('tdp', '20', user={som: self.SOM})
        self.assertEqual((self.json(r)['tdp']['watts'], r['files']['.local/state/nimbus/tdp'][2]), (20, '20\n'))
        self.assertIn('PerformanceProfile s custom', r['files']['asked'][2])
        ctl = {'powerprofilesctl': '#!/bin/sh\necho "$@" >> "$HOME/asked2"\n[ "$1" = get ] && echo balanced\nexit 0\n'}
        for a in self.ALL:
            self.on(*a, system={upower: {'ActiveProfile': 'x'}}, tools=ctl)

    def test_handheld_daemon(self):
        som = {'com.steampowered.SteamOSManager1': {'TdpLimit': 0}}
        off = copy.deepcopy(old.STATE)
        off['hhd']['steamos']['tdp_status'] = 'disabled'
        balanced = copy.deepcopy(old.STATE)
        balanced['tdp']['unified']['tdp']['mode'] = 'balanced'
        for name, st in (('custom', old.STATE), ('balanced', balanced), ('off', off), ('no power', old.GO_STATE)):
            for more in ({}, {'stubborn': True}, {'broken': 'event'}):
                for a in self.ALL:
                    with self.subTest(name, more=more, a=a):
                        self.on(*a, hhd=((st, old.SETTINGS), more))
                        if a[0] == 'tdp':
                            self.on(*a, user=som, hhd=((st, old.SETTINGS), more))
        r = self.on('tdp', '20', hhd=('ally', {}))
        self.assertEqual((self.json(r)['tdp']['watts'], self.json(r)['tdp']['via']), (20, 'hhd'))
        self.assertIn('event?result {"type": "tdp", "tdp": 20}', self.said(r))

    def test_hearths_own(self):
        """hearth-admin, as CI's machine has a stand-in for it: it answers with $HOME/admin-tdp-info, and notes what it's asked."""
        if not os.path.exists('/usr/libexec/nimbus/hearth-admin'):
            self.fail('no stand-in for hearth-admin (hearth-helpers.yml makes one)')
        for info in ('{"method": "firmware", "min": 7, "max": 30, "watts": 22, "default": 15}', '{"method": "ryzenadj", "min": 5, "max": 20}', '{"method": null}', 'x\n{bad'):
            for a in self.ALL:
                self.on(*a, files={'admin-tdp-info': info, 'admin-tdp': 'log: fine\n{"ok": true}\n'}, tools={'pkexec': '#!/bin/sh\nexec "$@"\n'})
                self.on(*a, files={'admin-tdp-info': info, 'admin-tdp': 'error: no way\n'}, tools={'pkexec': '#!/bin/sh\nexec "$@"\n'})
                self.on(*a, files={'admin-tdp-info': info}, tools={'pkexec': '#!/bin/sh\necho "not you" >&2\nexit 126\n'})

    def test_other_uses(self):
        for a in (('mode', 'x'), ('tdp', 'x'), ('nope',), ('mode',), ()):
            self.on(*a)
        for a in self.ALL + ((),):
            self.same(*a, env=dict(self.env, HEARTH_SEAT='2'))


if __name__ == '__main__':
    unittest.main()
