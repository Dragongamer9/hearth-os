#!/usr/bin/env python3
"""What was saved while the system was still called Hearth goes on working, with the words brand.py has put in and without them.  test_kept_words.py"""
import importlib.machinery
import importlib.util
import json
import os
import re
import sys

sys.dont_write_bytecode = True
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../..'))
SHELL = os.path.join(REPO, 'hosts/linux/desktop/shell')
sys.path.insert(0, SHELL)


def load(p):
    n = re.sub(r'\W', '_', p)
    s = importlib.util.spec_from_loader(n, importlib.machinery.SourceFileLoader(n, os.path.join(SHELL, p)))
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m


rd = load('hearth-remote-desktop')
assert rd.same_key('Hearth 1a2b3c4d', 'Brackhorn 1a2b3c4d') and rd.same_key('Brackhorn 1a2b3c4d', 'Brackhorn 1a2b3c4d'), "a family PC's pairing"
assert not rd.same_key('Hearth 1a2b3c4d', 'Hearth 1a2b3c4e') and not rd.same_key(None, None) and not rd.same_key('TV', 'TV')
letters = load('hearth_drive_letters.py')
for name in ('Hearth', 'Brackhorn'):
    c = {'home': '/home/a', 'user': 'a', 'users': '/home', 'apps': [{'name': name, 'path': '/usr/x'}]}
    assert letters.from_c('C:\\Program Files\\' + name + '\\y', c) == {'path': '/usr/x/y'}
assert letters.from_c('C:\\Program Files\\Hearth\\y', c) == {'path': '/usr/x/y'}, 'our own folder by its old path'
app = load('hearth-notify').HEARTH_APP
qml = re.search(r'hearthApp: /(.*?)/i', open(os.path.join(SHELL, 'NotifyRules.qml'), encoding='utf-8').read())[1]
for name in ('Hearth', 'Brackhorn', 'Brackhorn Settings'):
    assert app.match(name) and re.match(qml, name, re.I), 'our own warnings are never turned off: ' + name
assert not app.match('Firefox')
ev = load('hearth_reliability.py').restore_events([{'created': 1, 'title': t, 'kind': 'update', 'id': t} for t in ('Hearth 1.18', 'Brackhorn 1.0.4')])
assert len(ev) == 2 and all(' updated to 1.' in e['t'] for e in ev), 'restore points made under either name: %s' % ev
helper = open(os.path.join(REPO, 'os/system_files/usr/libexec/nimbus/hearth-home-server-helper'), encoding='utf-8').read()
env = {}
exec('\n'.join(l for l in helper.split('\n') if l.startswith('PERSON_GECOS')), env)
assert env['PERSON_GECOS'] in env['PERSON_GECOSES'] and {x.split()[0] for x in env['PERSON_GECOSES']} == {'Hearth', 'Brackhorn'}, "the home server's people"
# the words settings are saved by
looks = json.load(open(os.path.join(REPO, 'hosts/linux/desktop/theme/palettes.json'), encoding='utf-8'))
assert 'hearth' in looks and looks['hearth']['label'] in ('Hearth', 'Brackhorn')
for f in ('SetSounds.qml', 'AppMenuPicker.qml'):
    assert re.search(r'value: "hearth", label: "(Hearth|Brackhorn)"', open(os.path.join(SHELL, f), encoding='utf-8').read()), f
print('what was saved under the name before goes on working')
