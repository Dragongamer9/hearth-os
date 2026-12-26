"""hearth-posture, hearth-kbd-lights and hearth-screen-power, both ways."""
import json
import os
import unittest

from pair import Pair

SETTINGS = '.local/share/nimbus/desktop.json'
ON = json.dumps({'kbdLights': True, 'look': 'hearth'})


def leds(*lights):
    f = {}
    for name, index, mx in lights:
        f['leds/%s/multi_intensity' % name] = '0 0 0\n'
        if index is not None:
            f['leds/%s/multi_index' % name] = index
        if mx is not None:
            f['leds/%s/max_brightness' % name] = mx
    return f


class KbdLights(Pair):
    program = 'hearth-kbd-lights'
    env = {'HEARTH_LEDS_DIR': '~/leds'}
    # Notes what it was asked, answers the list with a keyboard, a mouse and another keyboard.
    openrgb = ('#!/bin/sh\necho "$@" >> "$HOME/asked"\ncase "$1" in --list-devices) printf "0: Board\\n  Type:           Keyboard\\n1: Mouse\\n'
               '  Type:           Mouse\\n12: Other\\n  Type: keyboard\\n";; esac\n%s')

    def test_status(self):
        self.same('status', env=self.env)
        self.same('status', env=self.env, files={**leds(('a::kbd_backlight', 'red green blue\n', '255\n'), ('b::kbd_backlight_1', None, None)), SETTINGS: ON},
                  check=lambda r: self.assertEqual(len(self.json(r)['leds']), 2))
        self.same('status', env=self.env, tools={'openrgb': self.openrgb % ''}, check=lambda r: self.assertEqual(self.json(r)['way'], 'openrgb'))

    def test_apply(self):
        lights = leds(('a::kbd_backlight', 'blue green red white\n', '255\n'), ('b::kbd_backlight', 'red green blue', '100'), ('c::kbd_backlight', None, 'x'))
        for colour in ('#1a9fff', '#FFFFFF', '#010203', '#808080'):
            self.same('apply', colour, env=self.env, files={**lights, SETTINGS: ON}, check=lambda r: self.assertEqual(self.json(r)['wrote'], 3))

    def test_nothing_is_written_with_the_switch_off(self):
        lights = leds(('a::kbd_backlight', 'red green blue', '255'))
        for settings in (None, '{"kbdLights": false}', '{"kbdLights": 1}', '{"kbdLights": tr', '[]', ''):
            f = dict(lights, **({SETTINGS: settings} if settings is not None else {}))
            self.same('apply', '#ff0000', env=self.env, files=f, check=lambda r: self.assertEqual(r['files']['leds/a::kbd_backlight/multi_intensity'][2], '0 0 0\n'))

    def test_openrgb(self):
        self.same('apply', '#1A9FFF', env=self.env, files={SETTINGS: ON}, tools={'openrgb': self.openrgb % ''},
                  check=lambda r: self.assertIn('--device 12 --mode static --color 1a9fff', r['files']['asked'][2]))
        self.same('apply', '#1a9fff', env=self.env, files={SETTINGS: ON}, tools={'openrgb': self.openrgb % 'exit 1'})

    def test_wrong_use_and_no_lights(self):
        for a in ([], ['apply'], ['apply', 'red'], ['apply', '#12345'], ['apply', '#12345g'], ['apply', '#123456', 'x'], ['nope']):
            self.same(*a, env=self.env)
        self.same('apply', '#123456', env=self.env, files={SETTINGS: ON}, check=lambda r: self.assertEqual(r['exit'], 1))


class ScreenPower(Pair):
    program = 'hearth-screen-power'
    wlopm = '#!/bin/sh\necho "$@" >> "$HOME/asked"\n[ $# = 0 ] && printf "DP-1 on\\nDP-3 on\\nHDMI-A-1 on\\n"\nexit %d\n'
    kscreen = ('#!/bin/sh\n[ "$1" = --help ] && { echo "  --dpms-excluded <name>"; exit 0; }\n'
               'echo "$KSCREEN_BACKEND $*" >> "$HOME/asked"\necho loud\nexit %d\n')
    # Stands in for python3 so hearth_main_screen.py's answer is the test's; hearth_rust.sh doesn't use it.
    exempt = '#!/bin/sh\necho "%s"\n'

    def test_labwc(self):
        for what in ('on', 'off', 'check', '', 'nope'):
            for keep in ('', 'DP-3', 'DP-3 DP-1 HDMI-A-1'):
                self.same(*[what] if what else [], env={'HEARTH_WM': 'labwc'}, tools={'wlopm': self.wlopm % 0, 'python3': self.exempt % keep})
        self.same('off', env={'HEARTH_WM': 'labwc'}, tools={'wlopm': self.wlopm % 0, 'python3': self.exempt % 'DP-3'},
                  check=lambda r: self.assertIn('--off DP-1 --off HDMI-A-1', r['files']['asked'][2]))
        self.same('on', env={'HEARTH_WM': 'labwc'}, tools={'wlopm': self.wlopm % 7}, check=lambda r: self.assertEqual(r['exit'], 7))
        self.same('check', env={'HEARTH_WM': 'labwc'}, check=lambda r: self.assertEqual(r['exit'], 1))

    def test_kwin(self):
        for env in ({'HEARTH_WM': 'kwin'}, {'XDG_CURRENT_DESKTOP': 'KDE'}, {'HEARTH_WM': 'kwin', 'KSCREEN_BACKEND': 'QScreen'}):
            for what in ('on', 'off', 'check', 'nope'):
                for keep in ('', 'DP-3 DP-1'):
                    self.same(what, env=env, tools={'kscreen-doctor': self.kscreen % 0, 'python3': self.exempt % keep})
        self.same('off', env={'HEARTH_WM': 'kwin'}, tools={'kscreen-doctor': self.kscreen % 5, 'python3': self.exempt % ''},
                  check=lambda r: self.assertEqual((r['exit'], r['out']), (5, '')))
        self.same('check', env={'HEARTH_WM': 'kwin'})


class Posture(Pair):
    program = 'hearth-posture'

    def test_wrong_use(self):
        self.same()
        self.same('nope')

    def test_devices(self):
        """The real devices of the PC the tests run on (test_devices.py makes some)."""
        self.same('devices')


if __name__ == '__main__':
    unittest.main()
