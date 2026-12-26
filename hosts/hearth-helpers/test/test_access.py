"""hearth-access, both ways: every setting in Desktop Mode (Firebox and stock labwc), Game Mode and neither, with stand-ins for the
programs it runs; what each was asked is compared, in order."""
import json
import os
import unittest

from pair import Pair

NOTE = '#!/bin/sh\necho "%s $@" >> "$HOME/asked"\n'
FILE = '.config/nimbus/accessibility.json'


class Access(Pair):
    program = 'hearth-access'
    TOOLS = {
        'labwc': NOTE % 'labwc' + '[ "$1" = --version ] && echo "labwc 0.9.2 (+xwayland)"\nexit 0\n',
        'gsettings': NOTE % 'gsettings' + '[ "$1" = get ] && echo "\'false\'"\nexit 0\n',
        'pactl': NOTE % 'pactl' + 'case "$*" in *modules*) cat "$HOME/modules" 2>/dev/null ;; get-default-sink) echo alsa.pro ;; esac\nexit 0\n',
        'xprop': NOTE % 'xprop', 'wtype': NOTE % 'wtype', 'pkill': NOTE % 'pkill', 'orca': NOTE % 'orca',
        'pgrep': NOTE % 'pgrep' + '[ -e "$HOME/orca-runs" ]\n',
        'hearth-gamma': NOTE % 'gamma' + 'exec sleep 2\n',
    }
    PLACES = {'firebox': {'LABWC_PID': '999999', 'FIREBOX_ACCESS': '1', 'FIREBOX_POINTER': '1', 'HEARTH_WM': 'labwc'}, 'labwc': {'HEARTH_DESKTOP_PID': '5', 'LABWC_PID': '999999'},
              'game': {'GAMESCOPE_WAYLAND_DISPLAY': 'gamescope-0', 'DISPLAY': ':1'}, 'game without a screen': {'HEARTH_GAME_MODE': '1'}, 'neither': {}}

    def ask(self, *a, where='firebox', tools=None, env=None, **kw):
        return self.same(*a, env=dict({'XDG_CONFIG_DIRS': '~/xdg'}, **self.PLACES[where], **(env or {})), tools=self.TOOLS if tools is None else tools, **kw)

    def test_status_and_what_was_saved(self):
        for where in self.PLACES:
            self.ask('status', where=where)
        odd = {'filter': 'sepia', 'magnifierZoom': 99, 'magnifierStep': 0.333, 'gameZoom': 'big', 'textScale': 1.23, 'screenReader': 'yes', 'magnifierSize': 'lens', 'dwellDelay': 1500.5, 'dwellTolerance': 1,
               'dwellClickType': 'x', 'filterStrength': True, 'highContrast': True, 'mine': 1}
        for text in (json.dumps(odd), '{"textScale": 1.4}', '{"textScale": 9}', '[]', '{broken', ''):
            self.ask('status', files={FILE: text})
            self.ask('status', files={FILE: text, FILE + '.bak': '{"filter": "invert"}'}, err=False)
        self.ask('status', tools={}, where='neither')
        k = '[Keyboard]\nStickyKeys=true\nSlowKeys[$i]=1\n'
        for files in ({'.config/kaccessrc': k}, {'xdg/kaccessrc': k, '.config/kaccessrc': '[Keyboard]\nSlowKeys=false\nStickyKeys=false\n[Mouse]\nMouseKeys=TRUE\n'}, {'.config/kaccessrc': '[Keyboard\nStickyKeys=true\n'}):
            self.ask('status', files=files)
            self.ask('status', files=files, where='labwc')

    def test_each_setting_everywhere(self):
        changes = [{'filter': f} for f in ('none', 'grayscale', 'invert', 'invert-brightness', 'protanopia', 'deuteranopia', 'tritanopia', 'nope')]
        changes += [{'gameZoom': 2.5}, {'gameZoom': 1}, {'magnifierZoom': 3}, {'magnifierSize': 'lens'}, {'textScale': 1.3}, {'highContrast': True}, {'largePointer': True}, {'screenReader': True}, {'screenReader': False},
                    {'monoAudio': True}, {'monoAudio': False}, {'dwellClick': True}, {'dwellDelay': 700}, {'stickyKeys': True}, {'mouseKeys': False}, {'visualBell': True}, {}, {'mine': 2}]
        for c in changes:
            for where in self.PLACES:
                with self.subTest(c, where=where):
                    self.ask('set', json.dumps(c), where=where, files={FILE: '{"mine": 1, "textScale": 1.15}'})
        r = self.ask('set', '{"filter": "protanopia"}', where='game')
        self.assertIn('hearth-protanopia.cube', r['files']['asked'][2])
        self.assertEqual(json.loads(r['files'][FILE][2])['filter'], 'protanopia')

    def test_when_a_program_fails_or_is_missing(self):
        for t in (dict(self.TOOLS, xprop='#!/bin/sh\nexit 1\n', wtype='#!/bin/sh\nexit 1\n', pactl='#!/bin/sh\nexit 1\n', **{'hearth-gamma': '#!/bin/sh\necho "log: x" >&2\necho "no ramp" >&2\nexit 1\n'}),
                  {k: v for k, v in self.TOOLS.items() if k in ('labwc', 'pgrep')}):
            for c in ({'filter': 'invert'}, {'gameZoom': 2}, {'monoAudio': True}, {'screenReader': True}):
                for where in ('firebox', 'game'):
                    self.ask('set', json.dumps(c), where=where, tools=t)
            self.ask('magnifier', 'in', tools=t)
            self.ask('screen-reader', 'on', tools=t)

    def test_starting_a_mode(self):
        f = {FILE: '{"filter": "invert", "gameZoom": 1.5, "screenReader": true, "monoAudio": true, "textScale": 1.5, "stickyKeys": true, "dwellClick": true}'}
        for where in self.PLACES:
            for a in ((), ('game',), ('desktop',), ('kwin',)):
                self.ask('apply', *a, where=where, files=f)
        self.ask('apply', files=dict(f, **{'modules': '7\tmodule-remap-sink\tsink_name=hearth_mono x\n9\tother\t\n'}))
        self.ask('set', '{"monoAudio": false}', files={'modules': '7\tmodule-remap-sink\tsink_name=hearth_mono x\n9\tother\t\n'})

    def test_the_other_commands(self):
        for w in ('on', 'off', 'toggle', 'x'):
            for files in ({}, {'orca-runs': ''}):
                self.ask('screen-reader', w, files=files)
        for w in ('in', 'out', 'off', 'x'):
            self.ask('magnifier', w)
        for f in ('grayscale', 'invert', 'invert-brightness', 'protanopia', 'deuteranopia', 'tritanopia', 'none', 'x'):
            self.ask('look', f)
            self.ask('look', f, env={'XDG_CACHE_HOME': '~/c'})
        for a in ((), ('nope',), ('status', 'x'), ('apply', 'x'), ('set', '[1]'), ('set', 'x'), ('set', '')):
            self.ask(*a)
        self.ask('set', stdin='{"filter": "invert"}\n')
        self.ask('set', stdin='')

    def test_firebox_is_told(self):
        """Firebox's own process gets the signal to read its settings again."""
        import signal
        import subprocess
        for c in ('{"dwellClick": true}', '{"dwellTolerance": 20}'):
            got = []
            for rust in (False, True):
                ours = subprocess.Popen(['sleep', '60'])
                try:
                    got.append(self.one(rust, ('set', c), None, dict(self.PLACES['firebox'], LABWC_PID=str(ours.pid)), None, self.TOOLS, None, 30)[0])
                    self.assertEqual(ours.wait(5), -signal.SIGHUP, 'told')
                finally:
                    ours.kill()
                    ours.wait()
            self.assertEqual(*got)
            self.assertEqual(self.json(got[1])['problems'], {})


if __name__ == '__main__':
    unittest.main()
