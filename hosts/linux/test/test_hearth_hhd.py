"""Tests for desktop/shell/hearth-hhd (Handheld Daemon's API: state, settings tree, the extra controls Hearth may
change) and the Handheld Daemon parts of hearth-controller and hearth-power, with a made-up HHD (its state and
settings as /api/v1/state and /api/v1/settings answer them, shortened)."""
import sys
sys.dont_write_bytecode = True
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import tempfile
import unittest
from unittest import mock

SHELL = pathlib.Path(__file__).resolve().parent.parent / 'desktop' / 'shell'


def load(name):
    loader = importlib.machinery.SourceFileLoader(name.replace('-', '_'), str(SHELL / name))
    spec = importlib.util.spec_from_loader(name.replace('-', '_'), loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


hh = load('hearth-hhd')
hc = load('hearth-controller')
hp = load('hearth-power')

STATE = {
    'controllers': {'rog_ally': {
        'controller_mode': {'mode': 'uinput', 'uinput': {'paddles_as': 'noob', 'nintendo_qam': False},
                            'dualsense': {'paddles_as': 'steam_input', 'led_support': False}},
        'imu': True, 'swap_xbox': False, 'nintendo_mode': False, 'imu_hz': 200}},
    'hhd': {'steamos': {'tdp_status': 'enabled', 'tdp_min': 5, 'tdp_max': 30, 'tdp_default': 15}, 'version': 'x'},
    'tdp': {'unified': {'tdp': {'mode': 'custom', 'custom': {'tdp': 17}}, 'fan_full_speed': False}},
    'rgb': {'handheld': {'mode': {'mode': 'solid', 'solid': {'brightness': 'high'}}}},
    'info': {'ac': True},
}
SETTINGS = {
    'controllers': {'rog_ally': {'type': 'container', 'title': 'Ally Controller', 'children': {
        'controller_mode': {'type': 'mode', 'modes': {
            'uinput': {'type': 'container', 'title': 'Xbox', 'children': {
                'paddles_as': {'type': 'multiple', 'options': {'steam_input': 'Steam Input (Elite)', 'noob': 'Keyboard/Overlay', 'disabled': 'Disabled'}},
                'nintendo_qam': {'type': 'bool'}}},
            'dualsense': {'type': 'container', 'title': 'Dualsense', 'children': {
                'paddles_as': {'type': 'multiple', 'options': {'steam_input': 'Steam Input (Edge)', 'touchpad': 'Touchpad Clicks'}},
                'led_support': {'type': 'bool'}}},
            'hori_steam': {'type': 'container', 'title': 'Steam Controller', 'children': {}}}},
        'imu': {'type': 'bool', 'title': 'Motion Support'},
        'imu_hz': {'type': 'discrete', 'options': [100, 200]},
        'swap_xbox': {'type': 'bool'},
        'nintendo_mode': {'type': 'bool'}}}},
    'tdp': {'unified': {'type': 'container', 'children': {
        'tdp': {'type': 'mode', 'modes': {'balanced': {'title': 'Balanced'}, 'custom': {'title': 'Custom'}, 'quiet': {'title': 'Quiet'}, 'performance': {'title': 'Performance'}}},
        'fan_full_speed': {'type': 'bool'}}}},
    'rgb': {'handheld': {'type': 'container', 'children': {'mode': {'type': 'mode', 'modes': {
        'disabled': {'title': 'Off'}, 'solid': {'title': 'Solid', 'children': {'brightness': {'type': 'multiple', 'options': {'low': 'Low', 'high': 'High'}}}},
        'rainbow': {'title': 'Rainbow'}}}}}},
}


class Api(unittest.TestCase):
    def test_unroll(self):
        u = hh.unroll({'a': {'b': 1, 'c': {'d': 'x'}}, 'e': [1]})
        self.assertEqual(u, {'a.b': 1, 'a.c.d': 'x', 'e': [1]})

    def test_controllers(self):
        c = hh.controllers(STATE, SETTINGS)
        self.assertEqual(len(c), 1)
        self.assertEqual(c[0]['key'], 'rog_ally')
        self.assertEqual(c[0]['name'], 'Ally Controller')
        self.assertEqual(c[0]['mode'], 'uinput')
        self.assertEqual(c[0]['modes'], ['uinput', 'dualsense', 'hori_steam'])
        self.assertIn('paddles_as', c[0]['children']['dualsense'])
        self.assertIs(c[0]['nintendo'], False)
        # Without the settings tree: the modes the state has.
        self.assertEqual(hh.controllers(STATE)[0]['modes'], ['uinput', 'dualsense'])

    def test_power_limit(self):
        t = hh.tdp_info(STATE, SETTINGS)
        self.assertTrue(t['enabled'])
        self.assertEqual((t['min'], t['max'], t['default'], t['watts'], t['driver']), (5, 30, 15, 17, 'unified'))
        self.assertIn('quiet', t['modes'])
        self.assertEqual(hh.hearth_mode('quiet'), 'power-saver')
        st = json.loads(json.dumps(STATE))
        st['tdp']['unified']['tdp']['mode'] = 'balanced'
        self.assertIsNone(hh.tdp_info(st)['watts'])
        st['hhd']['steamos']['tdp_status'] = 'conflict'
        self.assertFalse(hh.tdp_info(st)['enabled'])


# The Legion Go S and Legion Go as HHD 4.1.12 answers for them (device/legion_go/slim/controller.yml, tablet/controllers.yml,
# plugins/outputs.yml): the emulation mode is under xinput, not controller_mode. The owner's Legion Go S, Dec 24: Settings
# said "Handheld Daemon doesn't manage a controller here", and its controller type, layout and back buttons did nothing.
_OUT = {'uinput': {'type': 'container', 'title': 'Xbox', 'children': {
            'paddles_as': {'type': 'multiple', 'options': {'steam_input': 'Steam Input (Elite)', 'noob': 'Keyboard/Overlay', 'disabled': 'Disabled'}}}},
        'dualsense': {'type': 'container', 'title': 'Dualsense', 'children': {
            'paddles_as': {'type': 'multiple', 'options': {'steam_input': 'Steam Input (Edge)', 'touchpad': 'Touchpad Clicks'}}}}}
_XIN = {'mode': 'uinput', 'uinput': {'paddles_as': 'noob'}, 'dualsense': {'paddles_as': 'steam_input'}}
GOS_STATE = {'controllers': {'legion_gos': {
    'xinput': _XIN, 'mapping': {'mode': 'windows', 'windows': {'turbo': 'disabled'}}, 'touchpad': 'disabled', 'freq': '500hz',
    'swap_legion': False, 'nintendo_mode': False, 'select_reboots': True, 'shortcuts': True}}}
GOS_SETTINGS = {'controllers': {'legion_gos': {'type': 'container', 'title': 'Legion Controller', 'children': {
    'xinput': {'type': 'mode', 'title': 'Emulation Mode (X-Input)', 'modes': _OUT},
    'swap_legion': {'type': 'bool'}, 'nintendo_mode': {'type': 'bool'}}}}}
GO_STATE = {'controllers': {'legion_go': {'xinput': _XIN, 'imu': {'mode': 'right'}, 'swap_legion_v2': False, 'nintendo_mode': False}}}
GO_SETTINGS = {'controllers': {'legion_go': {'type': 'container', 'title': 'Legion Controllers', 'children': {
    'xinput': {'type': 'mode', 'modes': _OUT}, 'swap_legion_v2': {'type': 'bool'}, 'nintendo_mode': {'type': 'bool'},
    'imu': {'type': 'mode', 'modes': {'disabled': {'title': 'Disabled'}, 'left': {'title': 'Left'}, 'right': {'title': 'Right'}, 'both': {'title': 'Both'}}}}}}}


class LegionGo(unittest.TestCase):
    def test_its_controller_is_found(self):
        for st, sets, key in ((GOS_STATE, GOS_SETTINGS, 'legion_gos'), (GO_STATE, GO_SETTINGS, 'legion_go')):
            c = hh.controllers(st, sets)
            self.assertEqual([(d['key'], d['modeKey'], d['mode'], d['modes']) for d in c], [(key, 'xinput', 'uinput', ['uinput', 'dualsense'])])
            self.assertIs(c[0]['nintendo'], False)
            self.assertIn('paddles_as', c[0]['children']['dualsense'])
            self.assertEqual(hh.page(st, sets, {})['controllers'], [c[0]['name']])

    def test_settings_controller_page_works_on_it(self):
        fake = mock.Mock(wraps=hh)
        fake.state, fake.settings = (lambda: GOS_STATE), (lambda: GOS_SETTINGS)
        with mock.patch.object(hc, 'hhd', lambda: fake):
            st = hc.hhd_status()
        self.assertTrue(st['available'])
        self.assertIsNone(st['error'])
        self.assertFalse(st['nintendo'])   # the layout is off now
        self.assertIn('ds5', [t['id'] for t in st['types']])

    def test_changes_go_to_its_own_keys(self):
        d = hh.controllers(GOS_STATE, GOS_SETTINGS)[0]
        ch = hc.hhd_changes(d, {'target': 'ds5', 'map': dict(hc.NINTENDO)}, hh.unroll(GOS_STATE), None)
        self.assertEqual(ch, {'controllers.legion_gos.xinput.mode': 'dualsense', 'controllers.legion_gos.xinput.dualsense.paddles_as': 'touchpad',
                              'controllers.legion_gos.nintendo_mode': True})
        for k in ch:   # every one is a setting this device's HHD really has
            self.assertIsNotNone(hh.setting_node(GOS_SETTINGS, k), k)
        now = json.loads(json.dumps(GOS_STATE))
        now['controllers']['legion_gos']['xinput']['mode'] = 'dualsense'
        self.assertEqual(hc.hhd_changes(hh.controllers(now, GOS_SETTINGS)[0], {}, hh.unroll(now), 'uinput'), {'controllers.legion_gos.xinput.mode': 'uinput'})

    def test_choosing_a_type_reaches_hhd_and_automatic_goes_back(self):
        with tempfile.TemporaryDirectory() as t, mock.patch.dict(os.environ, {'XDG_STATE_HOME': t}):
            fake, sent, now = mock.Mock(wraps=hh), [], json.loads(json.dumps(GOS_STATE))

            def put(ch):
                sent.append(ch)
                for k, v in ch.items():
                    node = now
                    for part in k.split('.')[:-1]:
                        node = node[part]
                    node[k.split('.')[-1]] = v
            fake.state, fake.settings, fake.set_state = (lambda: now), (lambda: GOS_SETTINGS), put
            with mock.patch.object(hc, 'hhd', lambda: fake):
                hc.hhd_apply({'target': 'ds5', 'map': {}})
                self.assertEqual(hc.hhd_originals(), {'legion_gos': 'uinput'})
                hc.hhd_apply({'target': '', 'map': {}})
            self.assertEqual(now['controllers']['legion_gos']['xinput']['mode'], 'uinput')
            self.assertEqual(len(sent), 2)

    def test_back_buttons_gyro_and_legion_buttons_are_offered(self):
        self.assertEqual([c['key'] for c in hh.extras(GOS_STATE, GOS_SETTINGS)],
                         ['controllers.legion_gos.xinput.uinput.paddles_as', 'controllers.legion_gos.swap_legion'])
        self.assertEqual([c['key'] for c in hh.extras(GO_STATE, GO_SETTINGS)],
                         ['controllers.legion_go.imu.mode', 'controllers.legion_go.xinput.uinput.paddles_as', 'controllers.legion_go.swap_legion_v2'])


class Extras(unittest.TestCase):
    def test_setting_node(self):
        self.assertEqual(hh.setting_node(SETTINGS, 'controllers.rog_ally.imu')['type'], 'bool')
        self.assertEqual(hh.setting_node(SETTINGS, 'controllers.rog_ally.controller_mode.uinput.paddles_as')['type'], 'multiple')
        self.assertEqual(hh.setting_node(SETTINGS, 'rgb.handheld.mode.mode')['type'], 'mode')
        self.assertEqual(hh.setting_node(SETTINGS, 'rgb.handheld.mode.solid.brightness')['type'], 'multiple')
        self.assertIsNone(hh.setting_node(SETTINGS, 'controllers.rog_ally.nope'))
        self.assertIsNone(hh.setting_node(SETTINGS, 'controllers.legion_go.imu'))
        self.assertIsNone(hh.setting_node(SETTINGS, 'rgb'))

    def test_only_listed_settings_of_this_device(self):
        ex = hh.extras(STATE, SETTINGS)
        keys = [c['key'] for c in ex]
        self.assertEqual(keys, ['controllers.rog_ally.imu', 'controllers.rog_ally.controller_mode.uinput.paddles_as',
                                'controllers.rog_ally.swap_xbox', 'tdp.unified.fan_full_speed', 'rgb.handheld.mode.mode'])
        # Not: the back buttons of the DualSense mode (not in use), the Nintendo mode (Hearth's own row),
        # the IMU rate, the power mode.
        by = {c['key']: c for c in ex}
        self.assertEqual(by['controllers.rog_ally.imu'], dict(by['controllers.rog_ally.imu'], kind='bool', value=True, group='controller'))
        self.assertEqual([o['id'] for o in by['controllers.rog_ally.controller_mode.uinput.paddles_as']['options']], ['steam_input', 'noob', 'disabled'])
        self.assertEqual(by['rgb.handheld.mode.mode']['value'], 'solid')
        self.assertEqual([o['label'] for o in by['rgb.handheld.mode.mode']['options']], ['Off', 'Solid', 'Rainbow'])

    def test_a_value_hhd_does_not_offer_is_not_shown(self):
        st = json.loads(json.dumps(STATE))
        st['rgb']['handheld']['mode']['mode'] = 'something_new'
        self.assertNotIn('rgb.handheld.mode.mode', [c['key'] for c in hh.extras(st, SETTINGS)])
        self.assertEqual(hh.extras({}, SETTINGS), [])
        self.assertEqual(hh.extras(STATE, {}), [])

    def test_check_change(self):
        ex = hh.extras(STATE, SETTINGS)
        self.assertIs(hh.check_change(ex, 'controllers.rog_ally.imu', False), False)
        self.assertEqual(hh.check_change(ex, 'rgb.handheld.mode.mode', 'rainbow'), 'rainbow')
        for key, v in (('controllers.rog_ally.imu', 'yes'), ('rgb.handheld.mode.mode', 'disco'), ('hhd.settings.update_stable', True),
                       ('controllers.rog_ally.nintendo_mode', True), ('tdp.unified.tdp.mode', 'custom')):
            with self.assertRaises(hh.HhdError):
                hh.check_change(ex, key, v)
        self.assertIs(hh.parse_value('true'), True)
        self.assertIs(hh.parse_value('off'), False)
        self.assertEqual(hh.parse_value('noob'), 'noob')

    def test_set_sends_only_that_key(self):
        sent = []

        def fake(method, path, body=None, timeout=6):
            if path.startswith('/api/v1/state') and method == 'POST':
                sent.append(body)
                return STATE
            if path.startswith('/api/v1/state'):
                return STATE
            if path == '/api/v1/settings':
                return SETTINGS
            if path == '/api/v1/version':
                return {'version': 5}
            raise AssertionError(path)
        with mock.patch.object(hh, 'request', fake):
            out = hh.set_extra('tdp.unified.fan_full_speed', True)
            self.assertEqual(sent, [{'tdp.unified.fan_full_speed': True}])
            self.assertTrue(out['running'])
            with self.assertRaises(hh.HhdError):
                hh.set_extra('hhd.settings.tdp_enable', False)
            self.assertEqual(len(sent), 1)


class Controller(unittest.TestCase):
    def dev(self):
        return hh.controllers(STATE, SETTINGS)[0]

    def test_types_this_device_offers(self):
        ids = [t[0] for t in hc.hhd_types([self.dev()])]
        # xbox-elite falls back to Xbox with Steam Input back buttons (no xbox_elite mode with HHD's Steam Controller).
        self.assertEqual(ids, ['', 'xbox-elite', 'xbox-series', 'ds5', 'ds5-edge', 'deck'])
        self.assertEqual(hc.hhd_pick('xbox-elite', ['uinput']), ('uinput', {'paddles_as': 'steam_input'}))
        self.assertEqual(hc.hhd_pick('xbox-elite', ['xbox_elite', 'uinput']), ('xbox_elite', {}))
        self.assertIsNone(hc.hhd_pick('deck', ['uinput']))

    def test_changes(self):
        cur = hh.unroll(STATE)
        ch = hc.hhd_changes(self.dev(), {'map': {}, 'target': 'ds5'}, cur, None)
        self.assertEqual(ch, {'controllers.rog_ally.controller_mode.mode': 'dualsense',
                              'controllers.rog_ally.controller_mode.dualsense.paddles_as': 'touchpad'})
        # Nintendo layout: only when it's part of your settings.
        self.assertEqual(hc.hhd_changes(self.dev(), {'map': hc.NINTENDO, 'target': ''}, cur, None), {'controllers.rog_ally.nintendo_mode': True})
        self.assertEqual(hc.hhd_changes(self.dev(), {'map': {}, 'target': ''}, cur, None), {})
        # Automatic goes back to HHD's own choice from before.
        cur2 = dict(cur, **{'controllers.rog_ally.controller_mode.mode': 'dualsense'})
        self.assertEqual(hc.hhd_changes(self.dev(), {'map': {}, 'target': ''}, cur2, 'uinput'), {'controllers.rog_ally.controller_mode.mode': 'uinput'})
        # Reset turns the Nintendo mode off.
        cur3 = dict(cur, **{'controllers.rog_ally.nintendo_mode': True})
        d = dict(self.dev(), nintendo=True)
        self.assertEqual(hc.hhd_changes(d, {'map': {}, 'target': ''}, cur3, None, reset=True), {'controllers.rog_ally.nintendo_mode': False})

    def test_status_and_apply_through_hhd(self):
        sent = []
        tmp = tempfile.mkdtemp()

        class FakeHhd:
            HhdError = hh.HhdError
            unroll = staticmethod(hh.unroll)
            controllers = staticmethod(hh.controllers)
            available = staticmethod(lambda: True)
            state = staticmethod(lambda poll=False: STATE)
            settings = staticmethod(lambda: SETTINGS)
            set_state = staticmethod(lambda ch: sent.append(ch) or STATE)
        env = {'XDG_STATE_HOME': tmp, 'XDG_CONFIG_HOME': tmp}
        with mock.patch.dict(os.environ, env), mock.patch.object(hc, 'hhd', lambda: FakeHhd), mock.patch.object(hc, 'available', lambda: False):
            st = hc.status()
            self.assertEqual(st['backend'], 'hhd')
            self.assertEqual(st['buttons'], [])
            self.assertIs(st['nintendo'], False)
            self.assertIn('Handheld Daemon', st['devices'][0]['name'])
            hc.save_conf({'map': {}, 'target': 'deck'})
            hc.apply_all()
            self.assertEqual(sent[-1], {'controllers.rog_ally.controller_mode.mode': 'hori_steam'})
            self.assertEqual(hc.hhd_originals(), {'rog_ally': 'uinput'})   # what Automatic goes back to
            with self.assertRaises(RuntimeError):
                hc.cmd_set('South', 'East')   # single buttons: not through HHD


class Power(unittest.TestCase):
    def test_limit_from_hhd_set_through_steamos_manager_first(self):
        calls = []

        class FakeHhd:
            MODE_NAMES = hh.MODE_NAMES
            tdp_info = staticmethod(hh.tdp_info)
            hearth_mode = staticmethod(hh.hearth_mode)
            state = staticmethod(lambda poll=False: STATE)
            settings = staticmethod(lambda: SETTINGS)
            set_tdp = staticmethod(lambda w: calls.append(('hhd', w)) or w)

        def busctl(bus, *args, timeout=6):
            calls.append(('busctl',) + args[:2])
            if args[0] == 'introspect':
                return ''
            if args[0] == 'set-property':
                return ''
            raise hp.Fail('no such property')   # Anatase's SteamOS Manager can't say the current limit
        with mock.patch.object(hp, 'hhd', lambda: FakeHhd), mock.patch.object(hp, 'busctl', busctl), \
                mock.patch.object(hp, 'remember', lambda w: None), mock.patch.object(hp, 'remembered', lambda: None):
            st = hp.tdp_status()
            self.assertEqual(st, {'supported': True, 'watts': 17, 'min': 5, 'max': 30, 'via': 'hhd', 'mode': 'custom'})
            self.assertEqual(hp.set_tdp(17), 17)
            self.assertIn(('busctl', 'set-property', 'com.steampowered.SteamOSManager1'), calls)
            self.assertNotIn(('hhd', 17), calls)   # HHD had it after SteamOS Manager passed it on
            calls.clear()
            self.assertEqual(hp.set_tdp(12), 12)   # HHD still says 17: its own event then
            self.assertIn(('hhd', 12), calls)

    def fake_hhd(self, state):
        class FakeHhd:
            MODE_NAMES = hh.MODE_NAMES
            tdp_info = staticmethod(hh.tdp_info)
            hearth_mode = staticmethod(hh.hearth_mode)
            settings = staticmethod(lambda: SETTINGS)
        FakeHhd.state = staticmethod(lambda poll=False: state)
        FakeHhd.set_tdp = staticmethod(lambda w: w)
        return FakeHhd

    def test_never_writes_the_limit_itself_while_hhd_has_a_power_plugin(self):
        # HHD runs its power plugin, but its limit isn't on (or not ready yet): no ryzenadj, firmware or PowerStation.
        state = json.loads(json.dumps(STATE))
        state['hhd']['steamos']['tdp_status'] = 'disabled'
        def no(*a, **k):
            raise AssertionError('Hearth tried to write the power limit itself')
        def busctl(bus, *args, timeout=6):
            raise hp.Fail('no SteamOS Manager')
        with mock.patch.object(hp, 'hhd', lambda: self.fake_hhd(state)), mock.patch.object(hp, 'busctl', busctl), \
                mock.patch.object(hp, 'admin', no), mock.patch.object(hp, 'admin_tdp_info', no), mock.patch.object(hp, 'ps_card', no):
            st = hp.tdp_status()
            self.assertFalse(st['supported'])
            self.assertEqual(st['via'], 'hhd')
            with self.assertRaises(hp.Fail):
                hp.set_tdp(15)

    def test_hhd_without_a_power_plugin_leaves_hearths_own_ways(self):
        state = {k: v for k, v in STATE.items() if k != 'tdp'}
        state = json.loads(json.dumps(state))
        state['hhd']['steamos']['tdp_status'] = 'disabled'
        def busctl(bus, *args, timeout=6):
            raise hp.Fail('nothing')
        with mock.patch.object(hp, 'hhd', lambda: self.fake_hhd(state)), mock.patch.object(hp, 'busctl', busctl), \
                mock.patch.object(hp, 'admin_tdp_info', lambda: {'method': 'firmware', 'min': 5, 'max': 30, 'watts': 15}), \
                mock.patch.object(hp, 'remembered', lambda: None):
            self.assertEqual(hp.tdp_status()['via'], 'hearth:firmware')

    def test_status_skips_dbus_names_nobody_runs(self):
        # A desktop PC: HHD runs without a power plugin, power-profiles-daemon is held back by its drop-in, no
        # SteamOS Manager or PowerStation. Asking any of those names would wait for D-Bus activation to time out.
        asked = []

        def busctl(bus, *args, timeout=6):
            if 'list' in args:
                return 'org.freedesktop.systemd1 1 systemd root :1.1 init.scope - -\n' if bus == 'system' else ''
            asked.append((bus,) + args)
            raise AssertionError('asked a D-Bus name nobody holds: %r' % (args,))
        state = json.loads(json.dumps({k: v for k, v in STATE.items() if k != 'tdp'}))
        state['hhd']['steamos']['tdp_status'] = 'disabled'
        with mock.patch.object(hp, 'hhd', lambda: self.fake_hhd(state)), mock.patch.object(hp, 'busctl', busctl), \
                mock.patch.object(hp, '_NAMES', {}), mock.patch.object(hp.shutil, 'which', lambda n: '/usr/bin/' + n), \
                mock.patch.object(hp, 'admin_tdp_info', lambda: {}), \
                mock.patch.object(hp.subprocess, 'run', lambda *a, **k: (_ for _ in ()).throw(AssertionError('ran %r' % (a,)))):
            self.assertFalse(hp.mode_status()['supported'])
            self.assertEqual(hp.tdp_status(), {'supported': False, 'via': None})
        self.assertEqual(asked, [])

    def test_remembered_limit_is_kept_in_range(self):
        state = json.loads(json.dumps(STATE))
        state['tdp']['unified']['tdp']['custom'].pop('tdp')
        state['hhd']['steamos']['tdp_max'] = 20
        with mock.patch.object(hp, 'hhd', lambda: self.fake_hhd(state)), mock.patch.object(hp, 'busctl', lambda *a, **k: (_ for _ in ()).throw(hp.Fail('no'))), \
                mock.patch.object(hp, 'remembered', lambda: 30):
            st = hp.tdp_status()
        self.assertEqual((st['watts'], st['max']), (20, 20))

    def test_restore_leaves_hhds_own_limit(self):
        sets = []
        with mock.patch.object(hp, 'hhd', lambda: self.fake_hhd(STATE)), mock.patch.object(hp, 'remembered', lambda: 22), \
                mock.patch.object(hp, 'set_tdp', lambda w: sets.append(w) or w), mock.patch('builtins.print') as out:
            hp.cmd(['hearth-power', 'restore'])
        self.assertEqual(sets, [])
        self.assertIn('skipped', out.call_args[0][0])
        with mock.patch.object(hp, 'hhd', lambda: None), mock.patch.object(hp, 'remembered', lambda: 22), \
                mock.patch.object(hp, 'set_tdp', lambda w: sets.append(w) or w), mock.patch('builtins.print'):
            hp.cmd(['hearth-power', 'restore'])
        self.assertEqual(sets, [22])

    def test_extra_multi_seat_player_leaves_the_power_settings_to_player_1(self):
        def no(*a, **k):
            raise AssertionError('an extra player changed or asked about the whole PC\'s power settings')
        with mock.patch.dict(os.environ, {'HEARTH_SEAT': '2'}), mock.patch.object(hp, 'busctl', no), \
                mock.patch.object(hp, 'hhd', no), mock.patch.object(hp, 'admin', no), mock.patch.object(hp, 'set_tdp', no), \
                mock.patch.object(hp, 'set_mode', no), mock.patch.object(hp, 'remembered', lambda: 22), \
                mock.patch('builtins.print') as out:
            hp.cmd(['hearth-power', 'status'])
            st = json.loads(out.call_args[0][0])
            self.assertFalse(st['mode']['supported'])
            self.assertFalse(st['tdp']['supported'])
            hp.cmd(['hearth-power', 'restore'])
            self.assertIn('skipped', out.call_args[0][0])
            for args in (['tdp', '15'], ['mode', 'performance']):
                with self.assertRaises(hp.Fail):
                    hp.cmd(['hearth-power'] + args)


ROOT = SHELL.parents[3]
KINDS = {'container', 'mode', 'bool', 'multiple', 'discrete', 'int', 'float', 'action', 'display', 'custom'}


class HandheldDaemonPage(unittest.TestCase):
    """Settings › Controls › Handheld Daemon: Hearth's page for all of HHD's settings (ui/index.html, drawn from
    HHD's settings tree), its bridge calls (hearth-core), and the ways in (Game Mode's Settings, Quick Access,
    Mantel's Controller page through `nimbus --windowed --page hhd`)."""

    def setUp(self):
        self.ui = (ROOT / 'ui' / 'index.html').read_text()
        self.rs = (ROOT / 'hosts' / 'hearth-core' / 'src' / 'hhd.rs').read_text()
        self.bridge = (ROOT / 'hosts' / 'hearth-core' / 'src' / 'bridge.rs').read_text()

    def mock(self):
        import re
        m = re.search(r'^const HHD_MOCK = (\{.*\});$', self.ui, re.M)
        self.assertIsNotNone(m, 'the preview has no Handheld Daemon')
        return json.loads(m.group(1))

    def walk(self, node, key, out):
        """Every setting in the tree: (dotted key, entry); a mode's choice is '<key>.mode'."""
        t = node.get('type')
        self.assertIn(t, KINDS | {'version'}, key)
        if t != 'version':   # HHD adds its version entry after the merge, which fills these in for the rest
            for f in ('tags', 'title'):
                self.assertIn(f, node, key)
        if t == 'container':
            self.assertIsInstance(node['children'], dict, key)
            for k, v in node['children'].items():
                self.walk(v, key + '.' + k, out)
        elif t == 'mode':
            self.assertIsInstance(node['modes'], dict, key)
            out.append((key + '.mode', node))
            for k, v in node['modes'].items():
                self.assertEqual(v['type'], 'container', key + '.' + k)
                self.walk(v, key + '.' + k, out)
        elif t != 'version':
            out.append((key, node))

    def test_the_preview_has_a_whole_rog_ally(self):
        m = self.mock()
        sets, state = m['settings'], m['state']
        for sec in ('controllers', 'tdp', 'rgb', 'hhd'):
            self.assertIn(sec, sets)
        self.assertEqual(sets['hhd']['version']['value'], state['version'])
        leaves = []
        for sec, plugins in sets.items():
            for k, v in plugins.items():
                self.walk(v, sec + '.' + k, leaves)
        kinds = {n['type'] for _, n in leaves}
        for k in ('mode', 'bool', 'multiple', 'discrete', 'int', 'action', 'display'):
            self.assertIn(k, kinds)   # every kind the page draws is in the preview
        def val(k):
            v = state
            for p in k.split('.'):
                v = v.get(p) if isinstance(v, dict) else None
            return v
        for k, n in leaves:
            v = val(k)
            if n['type'] == 'mode':
                self.assertIn(v, n['modes'], k)
            elif n['type'] == 'bool' and v is not None:
                self.assertIsInstance(v, bool, k)
            elif n['type'] == 'multiple' and v is not None:
                self.assertIn(v, n['options'], k)
            elif n['type'] == 'discrete':
                self.assertIn(v, n['options'], k)
            elif n['type'] in ('int', 'float') and v is not None:
                self.assertLessEqual(n['min'], v, k)
                self.assertLessEqual(v, n['max'], k)
        # The Ally's power limit as HHD gives it: 5 to 30 W in its custom power mode.
        tdp = sets['tdp']['unified']['children']['tdp']['modes']['custom']['children']['tdp']
        self.assertEqual((tdp['min'], tdp['max']), (5, 30))

    def test_page_and_core_leave_out_the_same(self):
        import re
        ui = re.search(r"const HHD_SKIP = \[([^\]]*)\]", self.ui).group(1)
        rs = re.search(r'pub const SKIP_TAGS: &\[&str\] = &\[([^\]]*)\]', self.rs).group(1)
        self.assertEqual(re.findall(r"'([^']+)'", ui), re.findall(r'"([^"]+)"', rs))
        self.assertIn('hidden', re.findall(r'"([^"]+)"', rs))

    def test_bridge_calls_and_ways_in(self):
        for m in ('hhd.settings', 'hhd.state', 'hhd.set', 'hhd.status'):
            self.assertIn('"%s" =>' % m, self.bridge)
            self.assertIn("'%s':async" % m, self.ui)   # and the preview answers it
        self.assertIn('const PAGES: &[&str] = &["hhd"', self.bridge)
        self.assertIn("i.start==='hhd'", self.ui)
        qml = (SHELL / 'SetController.qml').read_text()
        self.assertIn('SettingsNav.openPage("handheld")', qml)   # Mantel's own page now (SetHandheld.qml)
        self.assertIn('data-act="hhdOpen"', self.ui)
        self.assertNotIn('Its other settings are in its own app', self.ui)
        self.assertIn("navigate('hhd'", (ROOT / 'tools' / 'ui-check.js').read_text())

    def test_quick_access_performance_uses_hhds_power_settings(self):
        """Quick Access › Performance on HHD systems: HHD's power section through the same renderer (no second one),
        Hearth's own power controls only without it, and a game keeps what's picked while it's in front."""
        self.assertIn('function hhdQamBody()', self.ui)
        self.assertIn('hhdKids(key, c)', self.ui[self.ui.index('function hhdQamBody()'):])
        self.assertIn("if(!hp && p.tdp && p.tdp.supported)", self.ui)
        self.assertIn("if(!hp && p.powerMode)", self.ui)
        self.assertIn("call('hhd.set',{key, value, state:true, game}", self.ui)
        self.assertIn('"perf.gamePowerForget" =>', self.bridge)
        self.assertIn("'perf.gamePowerForget':async", self.ui)
        self.assertIn('fn game_power_front(', self.bridge)
        # The settings a game keeps are the same on the page and in hearth-core.
        import re
        js = re.compile(re.search(r"const HHD_GAME_KEY = /(.*)/;", self.ui).group(1))
        for k, ok in [('tdp.unified.tdp.mode', True), ('tdp.asus.tdp.custom.tdp', True), ('tdp.unified.tdp.custom.boost', True),
                      ('tdp.unified.fan_full_speed', False), ('tdp.unified.tdp.balanced.x', False), ('controllers.rog_ally.imu', False)]:
            self.assertEqual(bool(js.match(k)), ok, k)



class MantelHandheldPage(unittest.TestCase):
    """Settings › Handheld (SetHandheld.qml): hearth-hhd page / apply, drawn from HHD's settings tree (the preview's
    whole ROG Ally from ui/index.html, the same made-up HHD desktop-test.yml serves for its screenshots)."""

    def setUp(self):
        import re
        ui = (ROOT / 'ui' / 'index.html').read_text()
        self.mock = json.loads(re.search(r'^const HHD_MOCK = (\{.*\});$', ui, re.M).group(1))
        self.page = hh.page(self.mock['state'], self.mock['settings'], self.mock.get('sections'))

    def items(self):
        return {i['key']: i for s in self.page['sections'] for i in s['items']}

    def test_every_section_and_kind_from_the_tree(self):
        self.assertTrue(self.page['running'])
        ids = [s['id'] for s in self.page['sections']]
        for sec in ('tdp', 'rgb', 'controllers', 'hhd'):
            self.assertIn(sec, ids)
        it = self.items()
        self.assertEqual(it['controllers.rog_ally.controller_mode.mode']['kind'], 'choice')
        self.assertEqual(it['controllers.rog_ally.imu']['kind'], 'bool')
        self.assertEqual(it['tdp.unified.tdp.mode']['kind'], 'choice')
        kinds = {i['kind'] for i in it.values()}
        for k in ('choice', 'bool', 'number', 'action', 'text'):
            self.assertIn(k, kinds)
        # Only the settings of the emulation mode in use.
        mode = it['controllers.rog_ally.controller_mode.mode']['value']
        for k in it:
            if k.startswith('controllers.rog_ally.controller_mode.') and k != 'controllers.rog_ally.controller_mode.mode':
                self.assertTrue(k.startswith('controllers.rog_ally.controller_mode.%s.' % mode), k)
        # Where Steam takes over in Steam Game Mode is said.
        notes = {s['id']: s['steamNote'] for s in self.page['sections']}
        self.assertIn('Steam', notes['tdp'])
        self.assertIn('Steam', notes['controllers'])

    def test_hidden_settings_never_appear_and_cant_be_set(self):
        sets = json.loads(json.dumps(self.mock['settings']))
        sets['controllers']['rog_ally']['children']['imu']['tags'] = ['hidden']
        p = hh.page(self.mock['state'], sets, None)
        self.assertNotIn('controllers.rog_ally.imu', {i['key'] for s in p['sections'] for i in s['items']})
        self.assertIsNone(hh.find(sets, 'controllers.rog_ally.imu'))
        self.assertTrue(set(re_list(ROOT / 'hosts/hearth-core/src/hhd.rs')) <= hh.SKIP_TAGS)

    def test_changes_are_checked_against_the_tree(self):
        sets, st = self.mock['settings'], self.mock['state']
        node, is_mode = hh.find(sets, 'controllers.rog_ally.controller_mode.mode')
        self.assertTrue(is_mode)
        self.assertEqual(hh.check_value(node, True, 'dualsense', None, 'k'), 'dualsense')
        with self.assertRaises(hh.HhdError):
            hh.check_value(node, True, 'no-such-mode', None, 'k')
        node, _ = hh.find(sets, 'controllers.rog_ally.imu')
        self.assertIs(hh.check_value(node, False, False, None, 'k'), False)
        with self.assertRaises(hh.HhdError):
            hh.check_value(node, False, 'yes', None, 'k')
        num = next(i for i in self.items().values() if i['kind'] == 'number')
        node, _ = hh.find(sets, num['key'])
        with self.assertRaises(hh.HhdError):
            hh.check_value(node, False, num['max'] + 1000, None, num['key'])
        self.assertIsNone(hh.find(sets, 'controllers.rog_ally'), 'a container has no value')

    def test_apply_sends_only_that_key_and_answers_with_the_page(self):
        sent = []
        mock_state = self.mock['state']
        with mock.patch.object(hh, 'available', return_value=True), \
                mock.patch.object(hh, 'state', return_value=mock_state), \
                mock.patch.object(hh, 'settings', return_value=self.mock['settings']), \
                mock.patch.object(hh, 'request', return_value=self.mock.get('sections') or {}), \
                mock.patch.object(hh, 'set_state', side_effect=lambda c: sent.append(c)):
            out = hh.apply_change('controllers.rog_ally.imu', False)
            self.assertEqual(sent, [{'controllers.rog_ally.imu': False}])
            self.assertTrue(out['running'])
            with self.assertRaises(hh.HhdError):
                hh.apply_change('hhd.http.no_such', True)
        with mock.patch.object(hh, 'available', return_value=False):
            self.assertEqual(hh.page(), {'running': False})

    def test_page_is_in_settings_and_quick_access(self):
        app = (SHELL / 'settings-pages.js').read_text()   # Hearth Settings' page registry: Gaming › Handheld
        self.assertIn('{ id: "handheld", file: "SetHandheld.qml", cat: "gaming"', app)
        qml = (SHELL / 'SetHandheld.qml').read_text()
        for w in ('helper: "hearth-hhd"', 'job.run(["page"]', '"apply", key, JSON.stringify(value)', "Handheld Daemon isn't running", 'steamNote'):
            self.assertIn(w, qml)
        self.assertIn('list: "handheld"', (SHELL / 'quick.js').read_text())   # quick settings' Power and Fan open it (the overhaul, hand-4)


def re_list(path):
    import re
    return re.findall(r'"([^"]+)"', re.search(r'pub const SKIP_TAGS: &\[&str\] = &\[([^\]]*)\]', path.read_text()).group(1))


if __name__ == '__main__':
    unittest.main()
