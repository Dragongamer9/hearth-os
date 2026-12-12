"""Controller apps own the controller (docs/CONTROLLER-FOCUS.md): which window is in front → what hearth-pad does.
Run: python3 -m unittest discover -s test -p 'test_*.py'"""
import sys
sys.dont_write_bytecode = True   # keep desktop/shell clean (it ships as-is)
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import socket
import tempfile
import unittest

SHELL = pathlib.Path(__file__).resolve().parent.parent / 'desktop' / 'shell'
loader = importlib.machinery.SourceFileLoader('hearth_pad_focus', str(SHELL / 'hearth-pad'))
spec = importlib.util.spec_from_loader('hearth_pad_focus', loader)
hp = importlib.util.module_from_spec(spec)
loader.exec_module(hp)


class Out:
    def __init__(self):
        self.log, self.sent, self.moved, self.wheeled = [], [], [0, 0], [0, 0]

    def move(self, dx, dy):
        self.moved[0] += dx
        self.moved[1] += dy

    def wheel(self, v, h):
        self.wheeled[0] += v
        self.wheeled[1] += h

    def press(self, name, down):
        self.log.append((name, down))

    def send(self, obj):
        self.sent.append(obj)

    def rumble(self, s, ms):
        pass


def press(pad, name, t=0.0, hold=0.05):
    pad.button(name, True, t)
    pad.button(name, False, t + hold)


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.old_log = hp.PAD_LOG
        hp.PAD_LOG = os.path.join(self.tmp.name, 'pad.log')
        self.addCleanup(setattr, hp, 'PAD_LOG', self.old_log)
        apps = os.path.join(self.tmp.name, 'controller-apps.json')
        with open(apps, 'w') as f:
            json.dump({'apps': [{'id': 'hearth-mods', 'name': 'Mods'}, {'id': 'io.github.dragongamer9.hearth.logs'}]}, f)
        self.appdir = os.path.join(self.tmp.name, 'applications')
        os.makedirs(self.appdir)
        self.owners = hp.Owners(apps, dirs=[self.appdir])
        # game-front.json and Mods' game-running files go to this test's own runtime folder
        old_run = os.environ.get('XDG_RUNTIME_DIR')
        self.run = os.path.join(self.tmp.name, 'run')
        os.makedirs(self.run)
        os.environ['XDG_RUNTIME_DIR'] = self.run
        self.addCleanup(lambda: os.environ.__setitem__('XDG_RUNTIME_DIR', old_run) if old_run is not None else os.environ.pop('XDG_RUNTIME_DIR', None))

    def make(self, **kw):
        out = Out()
        return hp.Pad(out, owners=self.owners, **kw), out

    def padlog(self):
        try:
            with open(hp.PAD_LOG) as f:
                return f.read()
        except OSError:
            return ''


class OwnersTest(Base):
    def test_listed_ids_any_case_and_desktop_suffix(self):
        self.assertTrue(self.owners.owns('hearth-mods'))
        self.assertTrue(self.owners.owns('Hearth-Mods.desktop'))
        self.assertTrue(self.owners.owns('io.github.dragongamer9.hearth.logs'))
        self.assertFalse(self.owners.owns('foot'))
        self.assertFalse(self.owners.owns(''))

    def test_desktop_key(self):
        with open(os.path.join(self.appdir, 'org.example.Game.desktop'), 'w') as f:
            f.write('[Desktop Entry]\nName=Game\nStartupWMClass=game-window\nX-Hearth-Controller=true\n'
                    '[Desktop Action new]\nX-Hearth-Controller=false\n')
        with open(os.path.join(self.appdir, 'plain.desktop'), 'w') as f:
            f.write('[Desktop Entry]\nName=Plain\nStartupWMClass=plain\n')
        with open(os.path.join(self.appdir, 'off.desktop'), 'w') as f:
            f.write('[Desktop Entry]\nName=Off\nX-Hearth-Controller=false\n')
        self.assertTrue(self.owners.owns('org.example.Game', now=100.0))
        self.assertTrue(self.owners.owns('game-window', now=100.0))
        self.assertFalse(self.owners.owns('plain', now=100.0))
        self.assertFalse(self.owners.owns('off', now=100.0))

    def test_desktop_rescan_is_rate_limited(self):
        self.assertFalse(self.owners.owns('late-app', now=10.0))
        with open(os.path.join(self.appdir, 'late-app.desktop'), 'w') as f:
            f.write('[Desktop Entry]\nName=Late\nX-Hearth-Controller=true\n')
        self.assertFalse(self.owners.owns('late-app', now=11.0))          # not looked again yet
        self.assertTrue(self.owners.owns('late-app', now=10.0 + hp.DESKTOP_RESCAN + 1))

    def test_claims_last_while_held(self):
        self.owners.claim('my-qml-app', 'a')
        self.owners.claim('my-qml-app', 'b')
        self.assertTrue(self.owners.owns('my-qml-app'))
        self.owners.drop('a')
        self.assertTrue(self.owners.owns('my-qml-app'))
        self.owners.unclaim('my-qml-app', 'b')
        self.assertFalse(self.owners.owns('my-qml-app'))

    def test_shipped_list_is_valid(self):
        data = json.loads((SHELL / 'controller-apps.json').read_text())
        ids = [hp.app_key(a['id']) for a in data['apps']]
        self.assertEqual(len(ids), len(set(ids)), 'an app id is listed twice')
        for must in ('hearth-mods', 'hearth-saves', 'hearth-controller-lab', 'hearth-photos', 'hearth-player',
                     'hearth-gamestore', 'beacon-app'):   # Hearth Games and Beacon read the controller (Nov 29)
            self.assertIn(must, ids)
        for a in data['apps']:
            self.assertTrue(a.get('name'), a)

    def test_missing_list_still_works(self):
        o = hp.Owners(os.path.join(self.tmp.name, 'nope.json'), dirs=[self.appdir])
        self.assertFalse(o.owns('hearth-mods'))
        self.assertIn('unreadable', self.padlog())


class FocusModeTest(Base):
    """focus {app} → the helper's mode."""

    def test_controller_app_in_front_gets_clean_input(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods', 'title': 'Mods'})
        self.assertEqual(pad.owner, 'hearth-mods')
        self.assertIn({'t': 'owner', 'app': 'hearth-mods', 'mouse': False}, out.sent)
        for b in ('a', 'b', 'x', 'y', 'rt', 'lt', 'l3', 'up', 'down', 'menu', 'view', 'lb', 'rb'):
            press(pad, b)
        pad.axes(0.9, 0.9, 1.0, 1.0)
        pad.tick(1.0, 0.05)
        self.assertEqual(out.log, [], 'no clicks or keys (no Alt+Tab either) while the app has the controller')
        self.assertEqual(out.moved, [0, 0])
        self.assertEqual(out.wheeled, [0, 0])
        self.assertFalse([m for m in out.sent if m.get('t') in ('launcher', 'help', 'osk')])
        self.assertIn("'hearth-mods' in front reads the controller itself", self.padlog())

    def test_other_window_gets_the_desktop_controls_back(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        pad.command({'cmd': 'focus', 'app': 'foot'})
        self.assertEqual(pad.owner, '')
        press(pad, 'a')
        self.assertEqual(out.log, [('BTN_LEFT', True), ('BTN_LEFT', False)])
        pad.axes(0, 0, 1.0, 0)
        pad.tick(1.0, 0.05)
        self.assertGreater(out.moved[0], 0)
        self.assertIn("'foot' in front: desktop controls on", self.padlog())

    def test_rust_apps_own_lb_rb_on_mantel(self):
        # Nov 29: in Settings' (or the Store's, Notes') controller layout, LB / RB are its pages, never Alt+Tab.
        for app in ('hearth-settings', 'hearth-store', 'hearth-notes'):
            pad, out = self.make()
            pad.command({'cmd': 'focus', 'app': app})
            for b in ('lb', 'rb', 'a', 'b', 'up'):
                press(pad, b)
            self.assertEqual(out.log, [], '%s reads these buttons itself: nothing typed, no Alt+Tab' % app)
        # The tabbed ones (Task Manager, Files, Resource Monitor, Retro...): LB / RB are their tabs.
        for app in ('hearth-g15-app', 'hearth-tasks', 'hearth-files', 'hearth-file-chooser', 'hearth-capture', 'hearth-resmon', 'hearth-retro'):
            pad, out = self.make()
            pad.command({'cmd': 'focus', 'app': app})
            press(pad, 'rb')
            self.assertIn(('KEY_LEFTCTRL', True), out.log, app)
            self.assertIn(('KEY_PAGEDOWN', True), out.log, app)
            self.assertNotIn(('KEY_LEFTALT', True), out.log, app)
            pad, out = self.make()
            pad.command({'cmd': 'focus', 'app': app})
            press(pad, 'lb')
            self.assertIn(('KEY_PAGEUP', True), out.log, app)
            self.assertNotIn(('KEY_LEFTALT', True), out.log, app)
        # Any other window: LB / RB still switch windows.
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'foot'})
        press(pad, 'rb')
        self.assertIn(('KEY_LEFTALT', True), out.log)

    def test_switch_releases_what_was_held(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'foot'})
        pad.button('a', True, 0.0)            # dragging on the desktop...
        pad.button('down', True, 0.0)
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})   # ...a controller app comes up
        self.assertIn(('BTN_LEFT', False), out.log)
        self.assertIn(('KEY_DOWN', False), out.log)

    def test_guide_still_opens_the_hearth_menu_and_holds_the_controller(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        self.assertFalse(pad.wants_grab, 'never held while the app reads it')
        pad.button('guide', True, 0.0)
        self.assertEqual(out.sent[-1], {'t': 'radial', 'open': True, 'sel': -1})
        self.assertTrue(pad.wants_grab, 'held while the Hearth menu is open: the app must not get those presses')
        pad.button('guide', False, 0.1)
        press(pad, 'right', 0.2)
        press(pad, 'a', 0.4)
        self.assertEqual(out.sent[-1], {'t': 'radial', 'open': False, 'pick': 2})
        self.assertFalse(pad.wants_grab, 'let go once it closed')
        self.assertEqual(out.log, [])

    def test_guide_x_keyboard_holds_the_controller(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        pad.button('guide', True, 0.0)
        press(pad, 'x', 0.05)
        pad.button('guide', False, 0.2)
        self.assertIn({'t': 'osk', 'open': True}, out.sent)
        pad.command({'cmd': 'osk', 'open': True})
        self.assertTrue(pad.wants_grab)
        press(pad, 'a', 0.5)                  # types on Hearth's keyboard, not in the app
        self.assertIn({'t': 'oskpad', 'b': 'a', 'down': True}, out.sent)
        pad.command({'cmd': 'osk', 'open': False})
        self.assertFalse(pad.wants_grab)

    def test_y_does_not_open_mantels_keyboard_in_a_controller_app(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        press(pad, 'y')
        self.assertNotIn({'t': 'osk', 'open': True}, out.sent)

    def test_guide_r3_gives_the_pointer_back_in_that_app(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        pad.button('guide', True, 0.0)
        press(pad, 'r3', 0.05)
        pad.button('guide', False, 0.2)
        self.assertTrue(pad.owner_mouse)
        self.assertEqual(pad.mode, 'desk', 'the Hearth menu Guide opened is closed again')
        self.assertIn({'t': 'owner', 'app': 'hearth-mods', 'mouse': True}, out.sent)
        self.assertTrue(pad.wants_grab, 'the app does not also act on the pointer\'s presses')
        press(pad, 'a', 0.5)
        self.assertEqual(out.log[-2:], [('BTN_LEFT', True), ('BTN_LEFT', False)])
        # Again: back to the app.
        pad.button('guide', True, 1.0)
        press(pad, 'r3', 1.05)
        pad.button('guide', False, 1.2)
        self.assertFalse(pad.owner_mouse)
        self.assertFalse(pad.wants_grab)
        n = len(out.log)
        press(pad, 'a', 1.5)
        self.assertEqual(len(out.log), n)

    def test_pointer_override_ends_with_the_window(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        pad.command({'cmd': 'padmouse'})
        self.assertTrue(pad.owner_mouse)
        pad.command({'cmd': 'focus', 'app': 'foot'})
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        self.assertFalse(pad.owner_mouse)

    def test_guide_r3_without_a_controller_app_does_nothing_special(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'foot'})
        pad.button('guide', True, 0.0)
        press(pad, 'r3', 0.05)
        self.assertFalse(pad.owner_mouse)
        self.assertNotIn('toast', [m.get('t') for m in out.sent])

    def test_hearth_menus_still_get_keys_over_a_controller_app(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        pad.command({'cmd': 'keys', 'on': True})     # Quick Access / the launcher opened over it
        press(pad, 'a')
        self.assertIn(('KEY_ENTER', True), out.log)
        pad.command({'cmd': 'keys', 'on': False})    # closed: the app has it again
        n = len(out.log)
        press(pad, 'a')
        self.assertEqual(len(out.log), n)

    def test_claim_over_the_socket_and_its_end(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'my-qml-app'})
        self.assertEqual(pad.owner, '')
        pad.command({'cmd': 'claim', 'app': 'my-qml-app', 'who': 7})
        self.assertEqual(pad.owner, 'my-qml-app')
        pad.command({'cmd': 'release', 'app': 'my-qml-app', 'who': 7})
        self.assertEqual(pad.owner, '')

    def test_other_modes_never_stand_aside(self):
        out = Out()
        game = hp.Pad(out, game=True, owners=self.owners)
        game.command({'cmd': 'focus', 'app': 'hearth-mods'})
        self.assertEqual(game.owner, '')
        plain = Out()
        pad = hp.Pad(plain)                   # no Owners: Plasma / GNOME / COSMIC / standalone
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        self.assertEqual(pad.owner, '')
        press(pad, 'a')
        self.assertEqual(plain.log, [('BTN_LEFT', True), ('BTN_LEFT', False)])

    def test_fullscreen_pause_and_owner_together(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        pad.command({'cmd': 'pause', 'on': True})
        pad.command({'cmd': 'pause', 'on': False})
        press(pad, 'a')
        self.assertEqual(out.log, [])


class GameInFrontTest(Base):
    """The owner, Dec 11, 2026: with NEFARAM (modded Skyrim, Mods → SKSE / Proton) in front, every press also drove
    Hearth (clicks, Esc, arrows, Alt+Tab, the launcher, Game Mode). A game in front owns the controller: nothing from
    here but Guide (the Hearth menu) and Menu + R3 (Hearth Overlay); back when it leaves the front."""

    def front(self):
        with open(os.path.join(self.run, 'hearth', 'game-front.json')) as f:
            return json.load(f)

    def test_the_rule(self):
        r = hp.game_reason
        self.assertEqual(r('steam_app_489830'), 'a Steam game')
        self.assertEqual(r('skyrimse.exe'), 'a Windows game (Wine / Proton)')
        self.assertEqual(r('SKSE64_Loader.exe'), 'a Windows game (Wine / Proton)')
        self.assertEqual(r('wine'), 'a Windows game (Wine / Proton)')
        self.assertEqual(r('explorer.exe'), 'a Windows game (Wine / Proton)')
        self.assertEqual(r('gamescope'), 'a Windows game (Wine / Proton)')
        self.assertEqual(r('mygame', running={'mygame.exe'}), 'a game Mods started')
        self.assertEqual(r('some-native-game', fullscreen=True), 'a full-screen app')
        self.assertEqual(r('foot'), '')
        self.assertEqual(r('firefox'), '')
        self.assertEqual(r(''), '')
        # Hearth's own windows never, even full screen
        for own in ('hearth-mods', 'io.github.dragongamer9.hearth.logs', 'org.quickshell', 'hearth-settings-app', 'nimbus'):
            self.assertEqual(r(own, fullscreen=True), '', own)

    def test_a_windowed_proton_game_gets_every_press(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'skyrimse.exe', 'title': 'Skyrim Special Edition', 'fullscreen': False})
        self.assertEqual(pad.owner, 'skyrimse.exe')
        self.assertIn({'t': 'game', 'on': True, 'app': 'skyrimse.exe', 'why': 'a Windows game (Wine / Proton)'}, out.sent)
        d = self.front()
        self.assertEqual((d['game'], d['app'], d['pid']), (True, 'skyrimse.exe', os.getpid()))
        for b in ('a', 'b', 'x', 'y', 'rt', 'lt', 'l3', 'up', 'down', 'left', 'right', 'menu', 'view', 'lb', 'rb'):
            press(pad, b)
        pad.button('view', True, 2.0)
        press(pad, 'menu', 2.05)               # View + Menu (Game Mode's way out elsewhere) does nothing here either
        pad.button('view', False, 2.2)
        pad.axes(0.9, 0.9, 1.0, 1.0)
        pad.tick(3.0, 0.05)
        self.assertEqual(out.log, [], 'no clicks, keys, Alt+Tab, Esc or arrows into the game')
        self.assertEqual(out.moved, [0, 0])
        self.assertEqual(out.wheeled, [0, 0])
        self.assertFalse([m for m in out.sent if m.get('t') in ('osk', 'launcher', 'help', 'overview')], out.sent)
        self.assertFalse(pad.wants_grab, 'the game reads the controller: never held')
        self.assertIn('is a Windows game (Wine / Proton)', self.padlog())

    def test_guide_still_opens_the_hearth_menu_over_a_game(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'steam_app_489830'})
        pad.button('guide', True, 0.0)
        self.assertEqual(out.sent[-1], {'t': 'radial', 'open': True, 'sel': -1})
        self.assertTrue(pad.wants_grab, 'held while the Hearth menu is open, so the game does not act on it')
        pad.button('guide', False, 0.1)
        pad.button('guide', True, 0.5)
        pad.button('guide', False, 0.6)
        self.assertFalse(pad.wants_grab, 'let go when it closes')
        self.assertEqual(out.log, [])

    def test_menu_r3_still_shows_hearth_overlay_over_a_game(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'skyrimse.exe'})
        pad.button('menu', True, 0.0)
        pad.button('r3', True, 0.05)
        self.assertTrue(any(down for _, down in out.log), 'MangoHud\'s keys are pressed')

    def test_back_to_hearth_when_the_game_leaves_the_front(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'skyrimse.exe'})
        pad.command({'cmd': 'focus', 'app': 'foot'})
        self.assertEqual(pad.owner, '')
        self.assertIn({'t': 'game', 'on': False, 'app': '', 'why': ''}, out.sent)
        self.assertFalse(self.front()['game'])
        press(pad, 'a')
        self.assertEqual(out.log, [('BTN_LEFT', True), ('BTN_LEFT', False)], 'the desktop controls are back')
        # Mods itself in front: its own controls (a controller app), but no game
        pad.command({'cmd': 'focus', 'app': 'hearth-mods'})
        self.assertFalse(self.front()['game'])

    def test_full_screen_counts_and_ends(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'native-game'})
        self.assertEqual(pad.owner, '')
        pad.command({'cmd': 'pause', 'on': True})
        self.assertEqual(pad.owner, 'native-game')
        self.assertEqual(self.front()['why'], 'a full-screen app')
        pad.command({'cmd': 'pause', 'on': False})
        self.assertEqual(pad.owner, '')
        self.assertFalse(self.front()['game'])

    def test_a_game_mods_started_is_known_by_its_window_name(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'nefaram-launcher'})
        self.assertEqual(pad.owner, '')
        folder = os.path.join(self.run, 'hearth', 'game-running')
        os.makedirs(folder)
        with open(os.path.join(folder, '%d.json' % os.getpid()), 'w') as f:
            json.dump({'pid': os.getpid(), 'title': 'organizer NEFARAM: SKSE', 'names': ['nefaram-launcher.exe']}, f)
        pad.tick(10.0, 0.05)                  # looked at again within 2 s
        self.assertEqual(pad.owner, 'nefaram-launcher')
        self.assertEqual(self.front()['why'], 'a game Mods started')
        os.remove(os.path.join(folder, '%d.json' % os.getpid()))
        pad.tick(13.0, 0.05)
        self.assertEqual(pad.owner, '')
        # a file left by a game whose process is gone counts for nothing
        with open(os.path.join(folder, 'old.json'), 'w') as f:
            json.dump({'pid': 999999999, 'names': ['nefaram-launcher.exe']}, f)
        self.assertEqual(hp.games_running(folder), set())

    def test_game_mode_helper_and_other_desktops_dont_write_it(self):
        out = Out()
        game = hp.Pad(out, game=True, owners=self.owners)
        game.command({'cmd': 'focus', 'app': 'skyrimse.exe'})
        self.assertEqual(game.owner, '')
        self.assertFalse(os.path.exists(os.path.join(self.run, 'hearth', 'game-front.json')))

    def test_mantel_reads_it(self):
        pad_qml = (SHELL / 'Pad.qml').read_text()
        self.assertIn('case "game": DeskState.gameFront', pad_qml)
        self.assertIn('m.fullscreen = fullscreenApp', pad_qml)
        for f in ('Islands.qml', 'Dock.qml', 'Bar.qml'):
            self.assertIn('DeskState.gameFront', (SHELL / f).read_text(), f + ': steps aside for a game')
        self.assertIn('property bool gameFront', (SHELL / 'DeskState.qml').read_text())


class SocketTest(Base):
    def test_claim_status_and_drop_on_close(self):
        pad, out = self.make()
        pad.command({'cmd': 'focus', 'app': 'my-qml-app'})
        path = os.path.join(self.tmp.name, 'run', 'hearth', 'pad.sock')
        link = hp.OwnerLink(path)
        self.addCleanup(link.srv.close)
        self.assertEqual(os.stat(path).st_mode & 0o777, 0o600)
        self.assertEqual(os.stat(os.path.dirname(path)).st_mode & 0o777, 0o700)
        c = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        c.connect(path)
        link.read(link.srv.fileno(), pad)     # accept
        (fd,) = list(link.cli)
        c.sendall(b'{"claim": "my-qml-app"}\n')
        link.read(fd, pad)
        reply = json.loads(c.recv(4096).decode())
        self.assertEqual(reply['owner'], 'my-qml-app')
        self.assertEqual(pad.owner, 'my-qml-app')
        c.close()
        link.read(fd, pad)                    # EOF: the claim goes with the connection
        self.assertEqual(pad.owner, '')
        self.assertEqual(link.cli, {})


class SimTest(Base):
    def test_sim_output_and_controller(self):
        out = hp.SimOutput(self.tmp.name)
        out.press('BTN_LEFT', True)
        out.move(3, -2)
        with open(os.path.join(self.tmp.name, 'out.log')) as f:
            self.assertEqual(f.read(), 'press BTN_LEFT 1\nmove 3 -2\n')
        sim = hp.SimController(self.tmp.name)
        with open(sim.path, 'a') as f:
            f.write('{"b": "a", "down": true}\n{"axes": [0, 0, 1, 0]}\nnot json\n')
        self.assertEqual(sim.poll(), 2)
        self.assertTrue(sim.btn['a'])
        self.assertEqual(sim.ax['rx'], 1.0)


class AppsTest(unittest.TestCase):
    """Every Hearth app that reads the controller uses the shared reader (ui/pad/hearth-gamepad.js) and is known as a
    controller app."""
    ROOT = SHELL.parent.parent.parent.parent

    def test_pad_sync_check(self):
        import subprocess
        r = subprocess.run([sys.executable, str(self.ROOT / 'tools' / 'pad-sync.py'), '--check'], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_shipped_desktop_files_say_so(self):
        for d in ('hosts/hearth-tools/desktop', 'os/system_files/usr/share/applications'):
            for f in sorted((self.ROOT / d).glob('*.desktop')):
                if f.name in ('hearth-player.desktop', 'hearth-calculator.desktop') or d.startswith('hosts/hearth-tools'):
                    self.assertTrue(hp.desktop_controller_ids(str(f)), f)

    def test_every_synced_app_is_listed(self):
        spec2 = importlib.util.spec_from_file_location('pad_sync', str(self.ROOT / 'tools' / 'pad-sync.py'))
        ps = importlib.util.module_from_spec(spec2)
        spec2.loader.exec_module(ps)
        listed = {hp.app_key(a['id']) for a in json.loads((SHELL / 'controller-apps.json').read_text())['apps']}
        for dest in ps.TARGETS:
            app = dest.split('/')[1]          # hosts/hearth-photos/ui → hearth-photos
            if app in ('hearth-gaming', 'hearth-tools', 'hearth-time'):
                continue                      # one program, several windows (listed by window)
            self.assertIn(app, listed, dest)


if __name__ == '__main__':
    unittest.main()
