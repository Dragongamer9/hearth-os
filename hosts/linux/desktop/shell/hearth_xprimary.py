"""The screen games open on, as Xwayland's primary under labwc (hearth-screens xprimary and xwatch; docs/SCREENS.md).

The owner's PC, Dec 29, 2026: Xwayland had no primary, so Steam opened at 640x480 and The First Descendant at 646x512, the
size of his cooler's LCD. `xrandr --output X --primary` also moves the screens so that they begin at 0,0 and asks for a new
screen size, which Xwayland refuses (BadMatch, RRSetScreenSize) whenever they begin elsewhere, so nothing was ever set. Here only RandR's SetOutputPrimary is sent (python-xlib), and the primary is read
back afterwards: what this says is what Xwayland has.

labwc starts Xwayland when the first X11 program opens and lets it end 10 s after the last one closed; each new one has no
primary, and one whose screen goes away loses it. watch() waits for those two things and does nothing in between:
- a new Xwayland: its program file is opened when it starts (inotify);
- a screen that came, went or changed: RandR's own events, on a connection that doesn't count as a program that's open
  (XFIXES 6's disconnect mode, as labwc's own connection), so Xwayland still ends when it would have.
A primary you set yourself (xrandr, another program) stays until the games screen changes, unless it's a cooler's screen.
"""
import contextlib
import ctypes
import fcntl
import os
import select
import shutil
import signal
import socket
import struct
import sys
import time

PROC = os.environ.get('HEARTH_XPRIMARY_PROC', '/proc')
LIMIT = 8            # seconds: an Xwayland that doesn't answer never holds anything up
SETTLE = 0.15        # a screen's change comes as several events
LATER = 1.5          # one more look after a change: the desktop's list and Xwayland's don't change at the same moment


class Trouble(Exception):
    """What went wrong, in words."""


@contextlib.contextmanager
def limit(seconds=LIMIT):
    """Ends what's inside after a while (python-xlib itself would wait for ever)."""
    def late(*_):
        raise Trouble('Xwayland didn\'t answer within %g seconds' % seconds)
    try:
        old = signal.signal(signal.SIGALRM, late)
    except ValueError:              # (not the main thread)
        yield
        return
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        yield
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, old)


def display_name():
    return (os.environ.get('DISPLAY') or ':0').split('.')[0]


def running(display):
    """The process id of this display's Xwayland, or 0. Asked without connecting: a connection would start one."""
    try:
        pids = [p for p in os.listdir(PROC) if p.isdigit()]
    except OSError:
        return 0
    for p in pids:
        try:
            with open(os.path.join(PROC, p, 'cmdline'), 'rb') as f:
                a = f.read().split(b'\0')
        except OSError:
            continue
        if os.path.basename(a[0]) == b'Xwayland' and display.encode() in a[1:]:
            return int(p)
    return 0


def decide(cur, pick, coolers, last, force=False):
    """What the primary should become: a screen's name, '' for none, or None to leave it. cur: the primary now ('' for
    none); last: the pick at the last look, so a primary you set yourself is left alone while the pick is the same."""
    if pick:
        if cur == pick:
            return None
        return pick if force or not cur or cur in coolers or pick != last else None
    return '' if cur in coolers else None


class Session:
    """One connection to Xwayland."""

    def __init__(self, display):
        try:
            from Xlib import display as xdisplay
        except ImportError:
            raise Trouble('python3-xlib isn\'t installed') from None
        try:
            self.d = xdisplay.Display(display)
        except Trouble:
            raise
        except Exception as e:  # noqa: BLE001 (python-xlib has many)
            raise Trouble('Xwayland can\'t be reached (%s)' % (str(e)[:120] or type(e).__name__)) from None
        if not self.d.has_extension('RANDR'):
            self.close()
            raise Trouble('Xwayland has no RandR')
        self.root = self.d.screen().root

    def outputs(self):
        """{name: id} of the screens that are plugged in and on."""
        res = self.root.xrandr_get_screen_resources_current()
        out = {}
        for i in res.outputs:
            o = self.d.xrandr_get_output_info(i, res.config_timestamp)
            if o.connection == 0 and o.crtc:
                out[o.name if isinstance(o.name, str) else o.name.decode('utf-8', 'replace')] = i
        return out

    def primary(self, outs):
        i = self.root.xrandr_get_output_primary().output
        return next((n for n, k in outs.items() if k == i), '')

    def set(self, name, outs):
        """Only SetOutputPrimary, and then what Xwayland says it has."""
        self.root.xrandr_set_output_primary(outs[name] if name else 0)
        self.d.sync()
        got = self.primary(outs)
        if got != name:
            raise Trouble('Xwayland kept %s as its primary' % (got or 'none'))

    def follow(self):
        """RandR's events from now on, without counting as an open program. False: this Xwayland can't do that."""
        from Xlib.ext import xfixes
        from Xlib.protocol import rq
        if not self.d.has_extension('XFIXES'):
            return False
        op = self.d.display.get_extension_major('XFIXES')
        v = xfixes.QueryVersion(display=self.d.display, opcode=op, major_version=6, minor_version=0)
        if v.major_version < 6:
            return False

        class SetClientDisconnectMode(rq.Request):
            _request = rq.Struct(rq.Card8('opcode'), rq.Opcode(33), rq.RequestLength(), rq.Card32('mode'))
        SetClientDisconnectMode(display=self.d.display, opcode=op, mode=1)       # XFixesClientDisconnectFlagTerminate
        self.root.xrandr_select_input(1 | 2 | 4)          # the screen, its CRTCs, its outputs
        self.d.sync()
        return True

    def changed(self):
        """Takes the events that are there; were there any?"""
        n = 0
        while self.d.pending_events():
            self.d.next_event()
            n += 1
        return n > 0

    def fileno(self):
        return self.d.fileno()

    def close(self):
        try:
            self.d.close()
        except Exception:  # noqa: BLE001 (it may be gone already)
            pass


def nudge(display):
    """Connects and leaves again. Xwayland decides to end when a program closes; one that closed in the moment before
    follow() had us counted as open, and Xwayland would stay for nothing."""
    try:
        n = int(display.lstrip(':'))
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(2)
            s.connect('/tmp/.X11-unix/X%d' % n)
            s.sendall(struct.pack('<BxHHHHxx', 0x6c, 11, 0, 0, 0))
            s.recv(8)
    except (OSError, ValueError):
        pass


def put(s, pick, coolers, last='', force=False):
    """Sets the primary if it should be. {primary, set} as Xwayland has it now."""
    outs = s.outputs()
    if pick and pick not in outs:
        if force:
            raise Trouble('Xwayland doesn\'t have the screen %s now' % pick)
        pick = ''
    cur = s.primary(outs)
    want = decide(cur, pick, coolers, last, force)
    if want is None:
        return {'primary': cur, 'set': False}
    s.set(want, outs)
    return {'primary': want, 'set': True}


def once(display, pick, coolers, force=True):
    """hearth-screens xprimary: one try, with the true result, or Trouble."""
    with limit():
        s = Session(display)
        try:
            return put(s, pick, coolers, pick, force)
        except Trouble:
            raise
        except Exception as e:  # noqa: BLE001
            raise Trouble('Xwayland ended or refused (%s)' % (str(e)[:120] or type(e).__name__)) from None
        finally:
            s.close()


# ------------------------------------------------------------------ the watcher

def lock_file(display):
    return os.path.join(os.environ.get('XDG_RUNTIME_DIR') or '/tmp', 'hearth-xprimary%s.lock' % display.replace(':', '-').replace('/', '_'))


def watching(display):
    """Is the watcher there for this display?"""
    try:
        with open(lock_file(display)) as f:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return False
    except BlockingIOError:
        return True
    except OSError:
        return False


class Starts:
    """Tells when Xwayland's program file is opened, which every start of it does."""
    OPEN, ATTRIB, GONE = 0x20, 0x4, 0x400 | 0x800 | 0x8000        # (deleted, moved, ignored: an update replaced it)

    def __init__(self, path):
        self.path, self.wd = path, -1
        self.libc = ctypes.CDLL(None, use_errno=True)
        self.fd = self.libc.inotify_init1(0o4000 | 0o2000000)     # non-blocking, close on exec
        if self.fd < 0 or not self.arm():
            raise Trouble('%s can\'t be watched' % path)

    def arm(self):
        self.wd = self.libc.inotify_add_watch(self.fd, os.fsencode(self.path), self.OPEN | self.ATTRIB | 0x400 | 0x800)
        return self.wd >= 0

    def read(self):
        """Takes the events; was it opened? After an update, the new file is watched instead."""
        try:
            b = os.read(self.fd, 65536)
        except BlockingIOError:
            return False
        opened = moved = False
        i = 0
        while i + 16 <= len(b):
            wd, mask, _, n = struct.unpack_from('iIII', b, i)
            i += 16 + n
            if wd != self.wd:
                continue
            opened = opened or bool(mask & self.OPEN)
            moved = moved or bool(mask & (self.ATTRIB | self.GONE))
        if moved:
            self.libc.inotify_rm_watch(self.fd, self.wd)
            for _ in range(40):
                if self.arm():
                    break
                time.sleep(0.25)
            else:
                raise Trouble('%s is gone' % self.path)
            opened = True             # (one may have started meanwhile)
        return opened


def end_with_parent():
    """Ends with Mantel (PR_SET_PDEATHSIG), which ends with the desktop."""
    parent = os.getppid()
    ctypes.CDLL(None).prctl(1, signal.SIGTERM, 0, 0, 0)
    if os.getppid() != parent:
        sys.exit(0)


def watch(look, log, display=None):
    """hearth-screens xwatch. look() gives (the games screen's name or '', the coolers' names) as the desktop has them now."""
    display = display or display_name()
    end_with_parent()
    signal.signal(signal.SIGTERM, lambda *_: os._exit(0))
    lock = open(lock_file(display), 'a')
    fcntl.flock(lock, fcntl.LOCK_EX)                  # never two: a second one waits here for the first one's end
    starts = Starts(os.environ.get('WLR_XWAYLAND') or shutil.which('Xwayland') or '/usr/bin/Xwayland')
    try:
        import importlib
        import Xlib.display
        for _, m in Xlib.ext.__extensions__:           # (all now, so a new Xwayland's first program isn't faster than this)
            importlib.import_module('Xlib.ext.' + m)
    except ImportError:
        raise Trouble('python3-xlib isn\'t installed') from None
    s, last, again, said = None, '', 0, ''

    def tell(text):
        nonlocal said
        if text != said:
            said = text
            log('Games screen: ' + text)

    def go(seen=None):
        nonlocal last
        pick, coolers = seen or look()
        with limit():
            r = put(s, pick, coolers, last)
        if r['set']:
            tell('Xwayland\'s primary is now %s' % (r['primary'] or 'none, rather than a cooler\'s screen'))
        last = pick or last

    def attach():
        """A new Xwayland. Its first program waits in the same queue as we do, so this is as early as it can be."""
        nonlocal s, last, again
        for _ in range(50):                           # (the file is opened just before the process has its name)
            if running(display):
                break
            time.sleep(0.02)
        else:
            return
        last, seen = '', look()                       # (while it's starting)
        with limit(20):
            for i in range(40):
                try:
                    s = Session(display)
                    break
                except Trouble:
                    if i == 39 or not running(display):
                        raise
                    time.sleep(0.05)
        go(seen)
        with limit():
            held = s.follow()
        if held:
            nudge(display)
            again = time.monotonic() + LATER
        else:
            tell('this Xwayland is too old to be followed; set once')
            s.close()
            s = None

    def safely(what):
        nonlocal s, again
        try:
            what()
        except Exception as e:  # noqa: BLE001 (Xwayland ended meanwhile, mostly: the next one starts afresh)
            if s:
                s.close()
            s, again = None, 0
            if running(display):
                tell(str(e)[:200] or type(e).__name__)

    if running(display):
        safely(attach)
    while True:
        try:
            events = bool(s) and s.changed()          # (some may have come in with an answer)
        except Exception:  # noqa: BLE001
            s.close()
            s, again, events = None, 0, False
        if not events:
            wait = max(0, again - time.monotonic()) if s and again else None
            ready = select.select([starts.fd] + ([s] if s else []), [], [], wait)[0]
            if s and s in ready:
                try:
                    events = s.changed()
                except Exception:  # noqa: BLE001 (Xwayland ended)
                    s.close()
                    s, again = None, 0
            if starts.fd in ready and starts.read() and not s:
                safely(attach)
                continue
        if s and events:
            time.sleep(SETTLE)
            again = time.monotonic() + LATER
            safely(lambda: (s.changed(), go()))
        elif s and again and time.monotonic() >= again:
            again = 0
            safely(go)
