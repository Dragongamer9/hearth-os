"""hearth-pad with real (made) controllers, as root where /dev/uinput works (the devices job in hearth-helpers.yml).

The same presses on an Xbox, PlayStation, Steam Deck, ROG Ally and Legion Go controller through the Python one and the
Rust one, reading what comes out of the virtual mouse and keyboard. Then what must never happen with the Rust one: a key or
button that stays down, a held controller that isn't given back, a controller that stops working."""
import json
import os
import queue
import select
import signal
import shutil
import subprocess
import tempfile
import threading
import time
import unittest

import evdev
from evdev import AbsInfo, UInput, ecodes as e

from pair import BIN, SHELL

NAMES = {v: k for k, v in e.ecodes.items() if k in ('BTN_LEFT', 'BTN_RIGHT', 'BTN_MIDDLE') or k.startswith('KEY_')}
FACE = [e.BTN_SOUTH, e.BTN_EAST, e.BTN_NORTH, e.BTN_WEST, e.BTN_TL, e.BTN_TR, e.BTN_SELECT, e.BTN_START, e.BTN_MODE, e.BTN_THUMBL, e.BTN_THUMBR]
STICK = AbsInfo(0, -32768, 32767, 16, 128, 0)
HAT = AbsInfo(0, -1, 1, 0, 0, 0)


def like_xbox(vendor, product, name):
    return dict(name=name, vendor=vendor, product=product, keys=FACE, right=(e.ABS_RX, e.ABS_RY), trigger=(e.ABS_Z, e.ABS_RZ), hat=True, x=e.BTN_NORTH, y=e.BTN_WEST, guide=e.BTN_MODE,
                abs=[(a, STICK) for a in (e.ABS_X, e.ABS_Y, e.ABS_RX, e.ABS_RY)] + [(a, AbsInfo(0, 0, 255, 0, 0, 0)) for a in (e.ABS_Z, e.ABS_RZ)] + [(e.ABS_HAT0X, HAT), (e.ABS_HAT0Y, HAT)])


SONY = AbsInfo(128, 0, 255, 0, 0, 0)
WIDE = AbsInfo(32768, 0, 65535, 0, 0, 0)
MODELS = {
    'Xbox (USB)': like_xbox(0x045e, 0x028e, 'Microsoft X-Box 360 pad'),
    'Xbox (Bluetooth, no driver)': dict(name='Xbox Wireless Controller', vendor=0x045e, product=0x0b13, keys=[k for k in FACE if k != e.BTN_MODE] + [e.KEY_HOMEPAGE],
                                        right=(e.ABS_Z, e.ABS_RZ), trigger=(e.ABS_BRAKE, e.ABS_GAS), hat=True, x=e.BTN_NORTH, y=e.BTN_WEST, guide=e.KEY_HOMEPAGE,
                                        abs=[(a, WIDE) for a in (e.ABS_X, e.ABS_Y, e.ABS_Z, e.ABS_RZ)] + [(a, AbsInfo(0, 0, 1023, 0, 0, 0)) for a in (e.ABS_BRAKE, e.ABS_GAS)]
                                        + [(e.ABS_HAT0X, HAT), (e.ABS_HAT0Y, HAT)]),
    'PlayStation': dict(name='DualSense Wireless Controller', vendor=0x054c, product=0x0ce6, keys=FACE + [e.BTN_TL2, e.BTN_TR2], right=(e.ABS_RX, e.ABS_RY), trigger=(e.ABS_Z, e.ABS_RZ),
                        hat=True, x=e.BTN_WEST, y=e.BTN_NORTH, guide=e.BTN_MODE, trigger_keys=(e.BTN_TL2, e.BTN_TR2),
                        abs=[(a, SONY) for a in (e.ABS_X, e.ABS_Y, e.ABS_RX, e.ABS_RY)] + [(a, AbsInfo(0, 0, 255, 0, 0, 0)) for a in (e.ABS_Z, e.ABS_RZ)] + [(e.ABS_HAT0X, HAT), (e.ABS_HAT0Y, HAT)]),
    'Steam Deck': dict(name='Steam Deck', vendor=0x28de, product=0x1205, keys=FACE + [e.BTN_TL2, e.BTN_TR2, e.BTN_DPAD_UP, e.BTN_DPAD_DOWN, e.BTN_DPAD_LEFT, e.BTN_DPAD_RIGHT],
                       right=(e.ABS_RX, e.ABS_RY), trigger=(e.ABS_HAT2Y, e.ABS_HAT2X), hat=False, x=e.BTN_NORTH, y=e.BTN_WEST, guide=e.BTN_MODE, trigger_keys=(e.BTN_TL2, e.BTN_TR2),
                       abs=[(a, STICK) for a in (e.ABS_X, e.ABS_Y, e.ABS_RX, e.ABS_RY)] + [(a, AbsInfo(0, 0, 32767, 0, 0, 0)) for a in (e.ABS_HAT2X, e.ABS_HAT2Y)]),
    'ROG Ally (Handheld Daemon)': like_xbox(0x045e, 0x0b00, 'Xbox Elite'),
    'Legion Go': like_xbox(0x17ef, 0x6182, 'Legion Controller for Windows'),
}


class FakePad:
    def __init__(self, model):
        self.m = m = MODELS[model]
        self.ui = UInput({e.EV_KEY: m['keys'], e.EV_ABS: m['abs']}, name=m['name'], vendor=m['vendor'], product=m['product'])
        self.info = dict(m['abs'])

    def key(self, code, down):
        self.ui.write(e.EV_KEY, code, int(down))
        self.ui.syn()

    def abs(self, code, value):
        self.ui.write(e.EV_ABS, code, value)
        self.ui.syn()

    def set(self, b, down):
        m = self.m
        hat = {'up': (e.ABS_HAT0Y, -1, e.BTN_DPAD_UP), 'down': (e.ABS_HAT0Y, 1, e.BTN_DPAD_DOWN), 'left': (e.ABS_HAT0X, -1, e.BTN_DPAD_LEFT), 'right': (e.ABS_HAT0X, 1, e.BTN_DPAD_RIGHT)}
        if b in hat:
            axis, v, key = hat[b]
            return self.abs(axis, v if down else 0) if m['hat'] else self.key(key, down)
        if b in ('lt', 'rt'):
            i = b == 'rt'
            code = m['trigger'][i]
            self.ui.write(e.EV_ABS, code, self.info[code].max if down else self.info[code].min)
            if 'trigger_keys' in m:
                self.ui.write(e.EV_KEY, m['trigger_keys'][i], int(down))
            return self.ui.syn()
        self.key({'a': e.BTN_SOUTH, 'b': e.BTN_EAST, 'x': m['x'], 'y': m['y'], 'lb': e.BTN_TL, 'rb': e.BTN_TR, 'view': e.BTN_SELECT, 'menu': e.BTN_START, 'guide': m['guide'],
                  'l3': e.BTN_THUMBL, 'r3': e.BTN_THUMBR}[b], down)

    def press(self, b, hold=0.05):
        self.set(b, True)
        time.sleep(hold)
        self.set(b, False)
        time.sleep(0.05)

    def stick(self, which, x, y):
        for code, v in zip(self.m['right'] if which == 'right' else (e.ABS_X, e.ABS_Y), (x, y)):
            i = self.info[code]
            self.ui.write(e.EV_ABS, code, int((i.max + i.min) / 2 + v * (i.max - i.min) / 2))
        self.ui.syn()

    def close(self):
        self.ui.close()


def own_devices():
    out = {}
    for p in evdev.list_devices():
        try:
            d = evdev.InputDevice(p)
        except OSError:
            continue
        if d.name in ('Hearth controller pointer', 'Hearth controller keyboard'):
            out[p] = d
        else:
            d.close()
    return out


class Helper:
    """hearth-pad as Hearth starts it, and a reader of everything its virtual devices send."""

    def __init__(self, way, *args):
        self.home = tempfile.mkdtemp(prefix='hh-')
        shutil.rmtree('/run/hearth-helpers-rust', ignore_errors=True)
        env = dict(os.environ, HOME=self.home, XDG_RUNTIME_DIR=self.home, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN, PYTHONDONTWRITEBYTECODE='1')
        env.pop('XDG_DATA_HOME', None)
        self.p = subprocess.Popen(['python3', os.path.join(SHELL, 'hearth-pad'), *args], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.said = queue.Queue()
        threading.Thread(target=lambda: [self.said.put(json.loads(l)) for l in self.p.stdout], daemon=True).start()
        self.events = []        # (time, device, name, value)
        self.down = {}          # what's held down now, by device: what a program reading them would think
        self.gone = set()
        self.devs = {}
        self.stop = False
        self.lock = threading.Lock()
        self.wait('ready')
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()
        until(lambda: len(self.devs) == 2, 3)

    def read(self):
        looked = 0
        while not self.stop:
            if time.monotonic() - looked > 0.02:
                looked = time.monotonic()
                for p, d in own_devices().items():
                    if p in self.devs:
                        d.close()
                    else:
                        self.devs[p] = d
                        self.down[p] = set()
            r, _, _ = select.select(list(self.devs.values()), [], [], 0.01)
            for d in r:
                try:
                    evs = list(d.read())
                except OSError:
                    self.devs.pop(d.path)
                    self.gone.add(d.path)
                    self.down.pop(d.path)
                    d.close()
                    continue
                with self.lock:
                    for ev in evs:
                        if ev.type == e.EV_KEY:
                            self.events.append((time.monotonic(), d.name, NAMES.get(ev.code, ev.code), ev.value))
                            (self.down[d.path].add if ev.value else self.down[d.path].discard)(ev.code)
                        elif ev.type == e.EV_REL:
                            self.events.append((time.monotonic(), d.name, e.REL[ev.code], ev.value))

    def held(self):
        return sorted(str(NAMES.get(c, c)) for s in list(self.down.values()) for c in s)

    def keys(self):
        with self.lock:
            return [(n, v) for _, _, n, v in self.events if not str(n).startswith('REL')]

    def clear(self):
        with self.lock:
            self.events.clear()

    def tell(self, **m):
        self.p.stdin.write(json.dumps(m) + '\n')
        self.p.stdin.flush()
        time.sleep(0.08)

    def wait(self, t, seconds=5.0):
        end = time.monotonic() + seconds
        while True:
            m = self.said.get(timeout=max(0.01, end - time.monotonic()))
            if m.get('t') == t:
                return m

    def messages(self):
        out = []
        while not self.said.empty():
            m = self.said.get()
            if m.get('t') not in ('used', 'padon'):
                out.append(m)
        return out

    def worker(self):
        with open('/proc/%d/task/%d/children' % (self.p.pid, self.p.pid)) as f:
            return int(f.read().split()[0])

    def exe(self):
        return os.path.basename(os.readlink('/proc/%d/exe' % self.p.pid))

    def log(self):
        with open(os.path.join(self.home, '.local/share/nimbus/pad.log')) as f:
            return f.read()

    def close(self):
        self.p.poll() is None and self.p.kill()
        self.p.wait()
        time.sleep(0.05)
        self.stop = True
        self.reader.join()
        for d in self.devs.values():
            d.close()
        self.p.stdin.close()
        shutil.rmtree(self.home, ignore_errors=True)


def until(what, seconds=3.0, text=''):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        r = what()
        if r:
            return r
        time.sleep(0.004)
    raise AssertionError('not within %s s %s' % (seconds, text() if callable(text) else text))


class Base(unittest.TestCase):
    maxDiff = None

    def pad(self, model='Xbox (USB)'):
        p = FakePad(model)
        self.addCleanup(p.close)
        return p

    def helper(self, way='rust', *args, pads=1):
        h = Helper(way, *args)
        self.addCleanup(h.close)
        until(lambda: 'controllers: /dev' in h.log(), 4)
        time.sleep(0.1)
        h.clear()
        h.messages()
        return h


class EveryModel(Base):
    def play(self, way, model):
        pad = FakePad(model)
        h = Helper(way)
        try:
            until(lambda: 'controllers: /dev' in h.log(), 4)
            time.sleep(0.2)
            h.clear()
            h.messages()
            for b in ('a', 'b', 'x', 'up', 'down', 'left', 'right', 'lt', 'rt', 'l3', 'rb', 'lb', 'y', 'menu'):
                pad.press(b)
            pad.set('view', True)
            time.sleep(0.05)
            for b in ('left', 'b', 'y'):
                pad.press(b)
            pad.set('view', False)
            time.sleep(1.1)                       # Alt+Tab lets go
            keys, said = h.keys(), h.messages()
            h.clear()
            pad.stick('right', 1.0, -0.5)
            time.sleep(0.3)
            pad.stick('right', 0, 0)
            pad.stick('left', 0, 1.0)
            time.sleep(0.2)
            pad.stick('left', 0, 0)
            time.sleep(0.05)
            with h.lock:
                rel = {n: (sum(v for _, _, m, v in h.events if m == n)) for n in ('REL_X', 'REL_Y', 'REL_WHEEL', 'REL_WHEEL_HI_RES')}
                h.events.clear()
            time.sleep(0.3)
            with h.lock:
                rest = list(h.events)
            pad.press('guide')
            pad.press('b')
            said += h.messages()
            return {'keys': keys, 'said': said, 'still at rest': rest, 'held': h.held()}, rel
        finally:
            h.close()
            pad.close()
            time.sleep(0.3)

    def test_the_same_from_python_and_rust(self):
        for model in MODELS:
            with self.subTest(model):
                python, a = self.play('python', model)
                rust, b = self.play('rust', model)
                self.assertEqual(python, rust)
                for x in (('BTN_LEFT', 1), ('BTN_LEFT', 0), ('BTN_RIGHT', 1), ('BTN_MIDDLE', 1), ('KEY_ESC', 1), ('KEY_UP', 1), ('KEY_LEFT', 0), ('KEY_LEFTMETA', 1), ('KEY_LEFTALT', 0)):
                    self.assertIn(x, rust['keys'], model)
                self.assertEqual((rust['held'], rust['still at rest']), ([], []))
                self.assertIn('osk', [m['t'] for m in rust['said']])
                self.assertIn('radial', [m['t'] for m in rust['said']])
                for n in a:                       # how far depends on the moment; not by a lot
                    self.assertGreater(a[n] * b[n], 0, '%s %s: %s %s' % (model, n, a, b))
                    self.assertLess(abs(a[n] - b[n]), abs(a[n]) * 0.35 + 1, '%s %s: %s %s' % (model, n, a, b))
                print('::notice title=hearth-pad %s::the same %d key and button events from both; pointer %s Python, %s Rust' % (model, len(rust['keys']), a['REL_X'], b['REL_X']))

    def test_the_same_virtual_devices(self):
        got = {}
        for way in ('python', 'rust'):
            h = Helper(way)
            got[way] = sorted((d.name, sorted((k, sorted(v)) for k, v in d.capabilities().items() if k), tuple(d.info)) for d in h.devs.values())
            h.close()
            time.sleep(0.3)
        self.assertEqual(got['python'], got['rust'])


class NothingStaysDown(Base):
    def test_unplugged_mid_press(self):
        for b, name in (('a', 'BTN_LEFT'), ('up', 'KEY_UP'), ('rt', 'BTN_LEFT')):
            pad = FakePad('Xbox (USB)')
            h = self.helper()
            pad.stick('right', 1, 0)
            pad.set(b, True)
            until(lambda: h.held() == [name], text=h.held)
            pad.close()
            until(lambda: h.held() == [], 1, h.held)
            time.sleep(0.2)
            h.clear()
            time.sleep(0.3)
            self.assertEqual(h.events, [], 'the pointer stands still')
            again = self.pad('PlayStation')      # and another one works straight away
            until(lambda: 'DualSense' in h.log(), 3)
            again.press('a')
            until(lambda: ('BTN_LEFT', 0) in h.keys())
            h.close()
            again.close()
            time.sleep(0.2)

    def test_two_controllers(self):
        one, two = self.pad('Xbox (USB)'), self.pad('PlayStation')
        h = self.helper()
        one.set('a', True)
        until(lambda: h.held() == ['BTN_LEFT'])
        two.set('a', True)
        two.set('up', True)
        until(lambda: h.held() == ['BTN_LEFT', 'KEY_UP'], text=h.held)
        one.set('a', False)
        time.sleep(0.2)
        self.assertEqual(h.held(), ['BTN_LEFT', 'KEY_UP'], 'the other one still holds it')
        two.close()
        until(lambda: h.held() == [], 1, h.held)
        one.press('b')
        until(lambda: ('KEY_ESC', 0) in h.keys())

    def test_a_game_takes_it_mid_press(self):
        """Another program holds the controller for itself while A is down and the stick is pushed: we never hear of the release."""
        pad = self.pad()
        h = self.helper()
        pad.set('a', True)
        pad.set('up', True)
        pad.stick('right', 1.0, 0)
        until(lambda: h.held() == ['BTN_LEFT', 'KEY_UP'], text=h.held)
        game = evdev.InputDevice(pad.ui.device.path)
        game.grab()
        try:
            pad.set('a', False)
            pad.set('up', False)
            pad.stick('right', 0, 0)
            t = time.monotonic()
            until(lambda: h.held() == [], 1.0, h.held)
            print('::notice title=hearth-pad::a controller taken by a game mid-press: let go %d ms after the release' % ((time.monotonic() - t) * 1000))
            time.sleep(0.6)
            h.clear()
            pad.set('a', True)                    # the game's press, not ours
            time.sleep(0.7)
            self.assertEqual((h.held(), h.events), ([], []))
            pad.set('a', False)
        finally:
            game.ungrab()
            game.close()
        time.sleep(0.1)
        pad.press('a')
        until(lambda: ('BTN_LEFT', 0) in h.keys(), text='it works again when the game gives it back')

    def test_held_up_so_long_that_the_kernel_throws_events_away(self):
        pad = self.pad()
        h = self.helper()
        pad.set('a', True)
        until(lambda: h.held() == ['BTN_LEFT'])
        w = h.worker()
        os.kill(w, signal.SIGSTOP)
        pad.set('a', False)
        for i in range(3000):
            pad.stick('left', 0.01 * (i % 5), 0)
        pad.stick('left', 0, 0)
        os.kill(w, signal.SIGCONT)
        until(lambda: h.held() == [], 1.5, h.held)

    def test_killed_holding_everything(self):
        pad = self.pad()
        h = self.helper()
        for sig in (signal.SIGKILL,):
            pad.press('rb')                       # Alt stays down for the window switcher
            pad.set('a', True)
            pad.set('up', True)
            until(lambda: h.held() == ['BTN_LEFT', 'KEY_LEFTALT', 'KEY_UP'], 0.8, h.held)
            old = set(h.devs)
            t = time.monotonic()
            os.kill(h.worker(), sig)
            until(lambda: old <= h.gone, 1)
            let_go = time.monotonic() - t
            self.assertEqual(h.held(), [])
            with h.lock:
                last = {}
                for _, _, n, v in h.events:
                    last[n] = v
            self.assertEqual({n: v for n, v in last.items() if v and not str(n).startswith('REL')}, {}, 'the kernel said let go, for each')
            until(lambda: len(h.devs) == 2, 1)
            back = time.monotonic() - t
            self.assertLess(back, 1.0)
            self.assertTrue(h.exe().startswith('python'))
            pad.set('a', False)
            pad.set('up', False)
            h.wait('ready')
            time.sleep(0.3)
            h.clear()
            pad.press('b')
            until(lambda: ('KEY_ESC', 0) in h.keys())
            print('::notice title=hearth-pad::killed with three keys held: all let go in %d ms, the Python one there in %d ms' % (let_go * 1000, back * 1000))

    def test_killed_while_it_holds_the_controller(self):
        pad = self.pad()
        h = self.helper()
        app = evdev.InputDevice(pad.ui.device.path)      # an app reading the controller
        self.addCleanup(app.close)
        heard = lambda: bool(select.select([app], [], [], 0.2)[0] and [x for x in app.read() if x.type == e.EV_KEY])
        h.tell(cmd='locked', on=True)
        pad.press('a')
        self.assertFalse(heard(), 'locked: nobody else hears it')
        until(lambda: ('KEY_ENTER', 0) in h.keys())
        os.kill(h.worker(), signal.SIGKILL)
        time.sleep(0.05)
        pad.press('a')
        self.assertTrue(heard(), 'given back')
        h.wait('ready')
        h.tell(cmd='locked', on=True)                    # Pad.qml says it again when the helper is ready
        time.sleep(0.3)
        pad.press('a')
        self.assertFalse(heard(), 'the Python one holds it while locked')

    def test_stopping(self):
        """The shell goes away (its pipe closes), or asks it to stop."""
        for how in ('pipe', 'term'):
            pad = self.pad()
            h = self.helper()
            pad.set('a', True)
            until(lambda: h.held() == ['BTN_LEFT'])
            w = h.worker()
            h.p.stdin.close() if how == 'pipe' else h.p.terminate()
            h.p.wait(2)
            until(lambda: not h.devs, 1)
            self.assertFalse(os.path.exists('/proc/%d' % w))
            h.close()
            pad.close()
            time.sleep(0.2)


class TheAppInFront(Base):
    def test_its_the_apps(self):
        pad = self.pad()
        h = self.helper()
        app = evdev.InputDevice(pad.ui.device.path)
        self.addCleanup(app.close)

        def heard():
            n = 0
            while select.select([app], [], [], 0.1)[0]:
                n += len([x for x in app.read() if x.type == e.EV_KEY])
            return n
        h.tell(cmd='focus', app='hearth-mods', title='Mods')
        for b in ('a', 'b', 'x', 'lb', 'rb', 'up', 'menu'):
            pad.press(b)
        self.assertEqual(h.keys(), [], 'nothing from us')
        self.assertGreater(heard(), 5, 'the app hears it')
        pad.press('guide')                                # the Hearth menu: ours alone while it's open
        time.sleep(0.1)
        heard()
        pad.press('down')
        self.assertEqual(heard(), 0)
        pad.press('b')
        time.sleep(0.2)
        heard()
        pad.press('a')
        self.assertGreater(heard(), 0, 'and given back')
        self.assertEqual(h.keys(), [])
        h.tell(cmd='focus', app='foot', title='')
        pad.press('a')
        until(lambda: ('BTN_LEFT', 0) in h.keys())

    def test_game_mode(self):
        for way in ('python', 'rust'):
            pad = FakePad('ROG Ally (Handheld Daemon)')
            h = self.helper(way, '--game')
            pad.press('a')
            pad.press('y')
            pad.press('guide')
            until(lambda: h.keys() == [('BTN_LEFT', 1), ('BTN_LEFT', 0)])
            pad.set('view', True)
            pad.set('menu', True)
            self.assertEqual(h.wait('mouse'), {'t': 'mouse', 'on': False})
            self.assertEqual(h.p.wait(2), 0)
            h.close()
            pad.close()
            time.sleep(0.2)


if __name__ == '__main__':
    unittest.main()
