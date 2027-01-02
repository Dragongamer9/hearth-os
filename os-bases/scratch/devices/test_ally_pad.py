"""A pretend ROG Ally (Xbox Ally, Ally X) on Handheld Daemon: every handheld's part loads, and a stick and a button moved on the pretend
controller come out of the controller games and Steam see. Runs in the started system, as root (checks.d/62-handheld.sh).

Jan 2, 2027: on the owner's ROG Xbox Ally nothing came through, on the desktop or in Steam. The Ally's part needs hidapi, which wasn't in
the system, and the check only asked whether Handheld Daemon itself starts."""
import importlib
import os
import pkgutil
import struct
import sys
import threading
import time

sys.path.insert(0, '/usr/lib/hhd/site')
import evdev  # noqa: E402
import hhd.device  # noqa: E402

bad = []
for m in pkgutil.walk_packages(hhd.device.__path__, 'hhd.device.', onerror=lambda n: bad.append(n)):
    try:
        importlib.import_module(m.name)
    except Exception as e:
        bad.append(f'{m.name}: {e!r}')
if bad:
    sys.exit('WRONG handhelds\' parts that don\'t load: ' + '; '.join(bad))
print('every handheld\'s part loads')

from hhd.controller.lib.hid import enumerate_unique  # noqa: E402
from hhd.device.rog_ally import base  # noqa: E402
from hhd.plugins import Config  # noqa: E402

# Its own numbers, not Asus's: Linux's Asus driver expects a real USB device behind those.
VID, PID = 0x1209, 0x0A11
base.ASUS_VID, base.ALLY_X_PID, base.ALLY_PID = VID, PID, PID

PAD = bytes.fromhex(
    '05010905a101'
    '050919012910150025017501951081 02'.replace(' ', '') +                  # 16 buttons: A is the first
    '050109300931150027ffff0000751095028102'                               # left stick
    '09330934150027ffff0000751095028102'                                   # right stick
    '09320935150026ff03751095028102'                                       # triggers
    'c0')
VENDOR = bytes.fromhex('0631ff0980a101855a0900150026ff0075089 53f8100'.replace(' ', '') + '0900953f9100' + '0900953fb100' + 'c0')
KEYS = bytes.fromhex('05010906a101050719002 9ff150026ff00750895088100c0'.replace(' ', ''))


class Uhid:
    """One of the handheld's USB parts (Documentation/hid/uhid.rst)."""
    def __init__(self, name, descriptor):
        self.fd = os.open('/dev/uhid', os.O_RDWR)
        os.write(self.fd, struct.pack('<I128s64s64sHHIIII4096s', 11, name.encode(), b'', b'', len(descriptor), 3, VID, PID, 0x100, 0, descriptor))
        threading.Thread(target=self.answer, daemon=True).start()

    def answer(self):
        while True:
            try:
                e = os.read(self.fd, 4380)
            except OSError:
                return
            kind = struct.unpack_from('<I', e)[0]
            if kind == 9:      # asked for a report: none
                os.write(self.fd, struct.pack('<IIHH4096s', 10, struct.unpack_from('<I', e, 4)[0], 5, 0, b''))
            elif kind == 13:   # given one: thanks
                os.write(self.fd, struct.pack('<IIH', 14, struct.unpack_from('<I', e, 4)[0], 0))

    def send(self, data):
        os.write(self.fd, struct.pack('<IH4096s', 12, len(data), data))


def until(what, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        r = what()
        if r:
            return r
        time.sleep(0.1)
    return None


def pad_report(buttons=0, x=0x8000):
    return struct.pack('<HHHHHHH', buttons, x, 0x8000, 0x8000, 0x8000, 0, 0)


pad, vendor, keys = Uhid('Pretend Ally pad', PAD), Uhid('Pretend Ally buttons', VENDOR), Uhid('Pretend Ally keys', KEYS)
if not until(lambda: len([d for d in enumerate_unique() if d['vendor_id'] == VID]) == 3):
    sys.exit(f'WRONG only these raw parts: {enumerate_unique()}')

off, again, woke = threading.Event(), threading.Event(), threading.Event()
conf = Config({
    'controller_mode': {'mode': 'uinput', 'uinput': {'paddles_as': 'noob', 'nintendo_qam': False}},
    'imu': False, 'imu_hz': 400, 'limits': {'mode': 'default'}, 'select_reboots': False, 'nintendo_mode': False,
    'swap_armory': False, 'swap_xbox': False, 'rgb_boot': False, 'rgb_charging': False})
t = threading.Thread(target=base.plugin_run, args=(conf, None, None, off, again, True, True, woke), daemon=True)
t.start()


def copy():
    for p in evdev.list_devices():
        d = evdev.InputDevice(p)
        if d.name == 'Handheld Daemon Controller':
            return d
        d.close()


try:
    out = until(lambda: woke.is_set() and copy())
    if not out:
        sys.exit('WRONG the controller games see never came: ' + ', '.join(evdev.InputDevice(p).name for p in evdev.list_devices()))
    seen = {}

    def moved():
        # (moved on and back: a report that says nothing new isn't passed on)
        pad.send(pad_report())
        time.sleep(0.05)
        pad.send(pad_report(1, 0xFFFF))
        time.sleep(0.05)
        while (e := out.read_one()) is not None:
            if e.type == evdev.ecodes.EV_ABS and e.code == evdev.ecodes.ABS_X:
                seen['stick'] = max(seen.get('stick', 0), e.value)
            if e.type == evdev.ecodes.EV_KEY and e.code == evdev.ecodes.BTN_A and e.value:
                seen['A'] = True
        return seen.get('stick', 0) > 30000 and seen.get('A')
    if not until(moved):
        sys.exit(f'WRONG the stick and A don\'t come through: {seen}')
    print('a pretend ROG Ally: the stick and A come out of', out.name)
finally:
    off.set()
    t.join(5)
