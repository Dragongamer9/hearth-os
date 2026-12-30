"""A virtual PC used the way a person uses one, for drive.py and drive_install.py: keys typed on its keyboard, pictures of its
screen, and a root shell on a line of its own (hearth.test.shell=ttyS1, only there because a test's start line asks for it)."""
import base64
import hashlib
import os
import random
import re
import select
import shutil
import socket
import subprocess
import threading
import time

fails = []
t0 = time.time()


def say(*a):
    print('[%4d s]' % (time.time() - t0), *a, flush=True)


def check(what, good, more=''):
    say(('ok   ' if good else 'WRONG') + ' ' + what + ((' · ' + str(more)[:600]) if more and not good else ''))
    if not good:
        fails.append(what)
    return good


def straight(ppm):
    """QEMU fills each row of its picture up to four bytes, which a PPM doesn't have: at 1366 across, every row stood a little
    further along than the one before, and all its colours were gone."""
    data = open(ppm, 'rb').read()
    m = re.match(rb'P6\s+(\d+)\s+(\d+)\s+\d+\s', data)
    if not m:
        return
    row, tall = int(m[1]) * 3, int(m[2])
    full = (row + 3) // 4 * 4
    if full != row and len(data) - m.end() == full * tall:
        open(ppm, 'wb').write(data[:m.end()] + b''.join(data[m.end() + i * full:m.end() + i * full + row] for i in range(tall)))


def room(boot, memory):
    """A PC started from the start-up image keeps the whole system in memory: in-memory.sh measures it, says so, and says how much that takes."""
    if '-initrd' not in boot:
        return memory
    out = os.path.dirname(boot[boot.index('-initrd') + 1])
    if not os.path.isdir(os.path.join(out, 'root')):
        return memory
    r = subprocess.run([os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'in-memory.sh'), out, str(memory)], capture_output=True, text=True)
    say(r.stderr.strip())
    if r.returncode or not r.stdout.strip().isdigit():
        raise SystemExit('WRONG: how much memory the system takes: ' + r.stderr[-400:])
    return int(r.stdout)


class Pc:
    def __init__(self, tag, boot, drives, gl=True, memory=9216, typed=False, deaf=False, plain=False, sound='none,id=snd'):
        """plain: an ordinary screen that needs no driver of its own. deaf: and nobody reads what's said there. typed: the serial line can be typed on too (firmware and hearth-boot read keys there: serial()).
        gl: a graphics card that draws in 3D (the build machine's render node). boot: QEMU's words for what it starts from. sound: where
        what it plays goes ("wav,id=snd,path=FILE": into a file)."""
        self.tag = tag
        self.inside = False
        self.heard = b''
        self.told = False      # (that the card broke)
        self.red = 0
        self.words = ''
        for f in ('mon.sock', 'sh.sock', 'con.sock'):
            if os.path.exists(f):
                os.remove(f)
        memory = room(boot, memory)
        if os.path.exists('/dev/kvm') and not os.access('/dev/kvm', os.W_OK):     # (putting a tool in gives it its old rights back: then it's many times slower)
            subprocess.run(['sudo', 'chmod', '666', '/dev/kvm'])
        accel = ['-enable-kvm', '-cpu', 'host'] if os.access('/dev/kvm', os.W_OK) else []
        # (PC_SIZE=1920x1080 in the environment: the screen's own size, instead of QEMU's 1280x800)
        size = ',xres=%s,yres=%s' % tuple(os.environ['PC_SIZE'].split('x')) if os.environ.get('PC_SIZE') else ''
        card = ['-display', 'egl-headless,rendernode=/dev/dri/renderD128', '-vga', 'none', '-device', 'virtio-gpu-gl-pci' + size] if gl else ['-display', 'none', '-vga', 'none', '-device', 'virtio-gpu-pci' + size]
        if plain:
            card = ['-display', 'none', '-vga', 'std']
        disks = [w for d in drives for w in ('-drive', 'file=%s,format=raw,if=virtio,discard=unmap' % d)]
        self.p = subprocess.Popen(['qemu-system-x86_64'] + accel + ['-machine', 'q35', '-m', str(memory), '-smp', '4'] + card + [
            '-device', 'virtio-keyboard-pci', '-device', 'virtio-tablet-pci'] + (['-chardev', 'socket,id=con,path=con.sock,server=on,wait=off,logfile=console-%s.log' % tag, '-serial', 'chardev:con'] if deaf else ['-serial', 'stdio'] if typed else ['-serial', 'file:console-%s.log' % tag]) + [
            '-chardev', 'socket,id=sh,path=sh.sock,server=on,wait=off', '-serial', 'chardev:sh', '-monitor', 'unix:mon.sock,server,nowait',
            '-nic', 'user,model=virtio-net-pci', '-audiodev', sound, '-device', 'intel-hda', '-device', 'hda-duplex,audiodev=snd'] + disks + boot, stderr=open('qemu-%s.log' % tag, 'w'), stdin=subprocess.PIPE if typed else None, stdout=open('console-%s.log' % tag, 'w') if typed and not deaf else None)
        self.mon = self.connect('mon.sock')
        self.sh = self.connect('sh.sock')
        # (Each letter takes a place in the socket: after a few hundred that nobody reads the serial line stands still.)
        self.con = self.connect('con.sock') if deaf else None
        # The firmware talks on the shell's line as well, and what it says is cut short when nobody reads it: read until listen().
        self.idle = typed and not deaf
        self.idler = threading.Thread(target=self.drain, daemon=True)
        if self.idle:
            self.idler.start()

    def connect(self, path):
        for _ in range(100):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(path)
                return s
            except OSError:
                if self.p.poll() is not None:
                    raise SystemExit('QEMU ended: ' + open('qemu-%s.log' % self.tag).read()[-1500:])
                time.sleep(0.2)
        raise SystemExit('no ' + path)

    def drain(self):
        while self.idle and self.p.poll() is None:
            if select.select([self.sh], [], [], 0.05)[0] and not self.sh.recv(65536):
                break

    def serial(self, keys):
        self.p.stdin.write(keys.encode())
        self.p.stdin.flush()

    def console(self):
        """All that was said on the serial line."""
        return re.sub(r'\x1b\[[0-9;=?]*[A-Za-z]', '', open('console-%s.log' % self.tag, errors='replace').read())

    def said(self, text, limit):
        end = time.time() + limit
        while time.time() < end:
            if text in self.console():
                return True
            if self.p.poll() is not None:
                return text in self.console()
            time.sleep(0.1)
        return False

    def monitor(self, line, wait=0.05):
        """A line for QEMU's monitor; what it answered."""
        self.mon.sendall(line.encode() + b'\n')
        time.sleep(wait)
        said = b''
        self.mon.setblocking(False)
        try:
            while True:
                d = self.mon.recv(65536)
                if not d:
                    break
                said += d
        except OSError:
            pass
        self.mon.setblocking(True)
        return re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', said.decode(errors='replace'))

    def key(self, *keys, wait=0.12):
        for k in keys:
            self.monitor('sendkey ' + k)
            time.sleep(wait)

    def type(self, text):
        for c in text:
            self.key({' ': 'spc', '-': 'minus', '.': 'dot'}.get(c, 'shift-' + c.lower() if c.isupper() else c), wait=0.07)

    def picture(self, name, close=False):
        """NAME.png: the virtual PC's screen, and what's written on it (read back off the picture; close: its middle
        looked at closer too). How many colours it has."""
        ppm, png = name + '.ppm', name + '.png'
        for f in (ppm, png):
            if os.path.exists(f):
                os.remove(f)
        said = '' if self.inside else self.monitor('screendump ' + os.path.abspath(ppm), 0.5)
        for _ in range(0 if self.inside else 30):
            if os.path.exists(ppm) and os.path.getsize(ppm) > 1000:
                break
            time.sleep(0.1)
        time.sleep(0.5)
        if os.path.exists(ppm):
            straight(ppm)
            with open(png, 'wb') as f:
                subprocess.run(['pnmtopng', ppm], stdout=f, stderr=subprocess.DEVNULL)
        else:
            # QEMU can't hand out the picture of a card that draws in 3D: the window manager's own copy of it, from inside.
            if not self.inside:
                say('QEMU has no picture of this card (%s): taken inside from here on' % ' '.join(said.split())[-160:])
            self.inside = True
            raw = b''
            for _ in range(4):          # (the line drops a letter now and then: the sum tells)
                t, code = self.run('rm -f /tmp/t.png; for d in /run/user/*; do for s in $d/wayland-*; do case $s in *.lock) ;; *) XDG_RUNTIME_DIR=$d WAYLAND_DISPLAY=${s##*/} timeout 15 grim -t png /tmp/t.png && break 2;; esac; done; done; echo "sum:$(sha256sum < /tmp/t.png | cut -c1-64)"; base64 -w 100 /tmp/t.png; rm -f /tmp/t.png', 150)
                lines = t.split('\n')
                want = [x[4:] for x in lines if x.startswith('sum:')]
                try:
                    raw = base64.b64decode(''.join(x for x in lines if re.fullmatch(r'[A-Za-z0-9+/=]+', x)))
                except ValueError:
                    raw = b''
                if want and hashlib.sha256(raw).hexdigest() == want[0] and raw[:4] == b'\x89PNG':
                    break
                raw = b''
            if not raw:
                check('a picture of the screen (%s)' % name, False, t[:300])
                return 0
            open(png, 'wb').write(raw)
            with open(ppm, 'wb') as f:
                subprocess.run(['pngtopnm', png], stdout=f, stderr=subprocess.DEVNULL)
        data = open(ppm, 'rb').read()
        data = data[re.match(rb'P6\s+\d+\s+\d+\s+\d+\s', data).end():]
        os.remove(ppm)
        colours = len(set(data[i:i + 3] for i in range(0, len(data) - 3, 3001 * 3)))
        # How much of it is the red Hearth says what's wrong in.
        self.red = sum(1 for i in range(0, len(data) - 2, 3) if data[i] > 190 and data[i + 1] < 140 and data[i + 2] < 140 and data[i] - data[i + 1] > 70)
        self.words = ''
        if shutil.which('tesseract'):
            # as it is, and as dark letters on white (light or red ones on dark are missed otherwise)
            red = 'pamchannel -tupletype GRAYSCALE 0 2>/dev/null | pamtopnm 2>/dev/null | pnminvert | pnmnorm -bpercent 2 -wpercent 50 2>/dev/null'
            how = ['pnmscale 2', 'pnmscale 2 | ' + red]
            if close:
                how += [c + ' | pnmscale 4 | ' + e for c in ('pamcut -left 380 -top 180 -width 520 -height 330', 'pamcut -left 380 -top 420 -width 520 -height 330') for e in ('cat', red)]
            big = ''.join(subprocess.run('pngtopnm %s 2>/dev/null | %s 2>/dev/null | tesseract stdin stdout --psm 11 2>/dev/null' % (png, h), shell=True, capture_output=True, text=True).stdout + ' / ' for h in how)
            self.words = ' '.join(big.split())
        if self.card_broke() and not self.told:
            self.told = True
            say("the build machine's virtual card broke, so pictures from here on may be old or empty: " + self.card_broke())
        say('picture %s.png (%d different colours looked at, %d dots of red); on it: %s' % (name, colours, self.red, self.words[:2600 if close else 700]))
        return colours

    def first_question(self, name='hearth-scratch-first-question', limit=60):
        """Somebody new is asked "How do you want your desktop?" (FirstStart.qml, as on Debian): answered with Enter, Hearth OS Mantel."""
        end = time.time() + limit
        there = False
        while time.time() < end and not there:
            self.picture(name)
            there = self.shows('want your desktop')
            if not there:
                time.sleep(3)
        if not check('somebody new is asked how they want their desktop', there, self.words[:300]):
            return
        self.key('ret')
        time.sleep(2)
        self.picture('first-answered')
        gone = not shutil.which('tesseract') or 'want your desktop' not in self.words.lower()
        check('Enter picks Hearth OS Mantel, and the desktop is there', gone, self.words[:300])

    def other_questions(self, limit=130):
        """What comes after it, one at a time and never over an open app: the first-run tour (Welcome & Tips, a window), then "Pick your browser".
        Closed as a person would, before anything is opened."""
        end = time.time() + limit
        while time.time() < end:
            self.picture('second-question')
            if self.shows('Pick your browser'):
                self.key('esc')
                time.sleep(2)
                return
            if shutil.which('tesseract') and self.shows('Welcome & Tips'):
                say('the tour is open: closed')
                self.key('alt-f4')
                time.sleep(2)
            time.sleep(4)

    def card_broke(self):
        """QEMU's own words when the build machine's drawing broke, or ''. From then on the virtual card shows an old picture, or a black one,
        or one with parts missing, whatever the PC inside does (Dec 29, 2026: on Firebox and on stock labwc alike, never on a card without 3D)."""
        try:
            with open('qemu-%s.log' % self.tag, errors='replace') as f:
                return next((x.strip() for x in f if x.startswith('qemu-system') and 'eglMakeCurrent failed' in x), '')
        except OSError:
            return ''

    def shows(self, *words):
        """Whether the last picture has one of these words on it."""
        return not shutil.which('tesseract') or any(w.lower() in self.words.lower() for w in words)

    def listen(self):
        """The shell answers (again): after a start or a restart."""
        ok = self.answers()
        if not ok:
            self.silent()
        if os.path.exists('console-%s.log' % self.tag) and 'Initramfs unpacking failed' in self.console():
            check('the whole system fits in the virtual PC\'s memory', False, 'the kernel: Initramfs unpacking failed. The end of the system is missing, so nothing after this means anything')
            return False
        return ok

    def silent(self):
        """It never answered: what can only be known now, in short lines the run's notes keep (run 52609970211 said "it starts" was wrong and nothing
        else). Did QEMU end or pause, how far had the system come, is its processor at work or standing still, had this machine run out of something."""
        def note(what, get):
            try:
                t = ' | '.join(x.strip() for x in str(get()).replace('\r', '').split('\n') if x.strip())
            except Exception as e:      # (whatever can't be told mustn't hide the rest)
                t = 'not known: %r' % e
            say('WRONG start, %s: %s' % (what, t))

        def tail(path, n):
            with open(path, errors='replace') as f:
                return re.sub(r'\x1b\[[0-9;=?]*[A-Za-z]', '', f.read())[-n:]

        def at():
            size = os.path.getsize('console-%s.log' % self.tag)
            t = self.monitor('info registers', 1)
            return 'RIP %s, HLT %s, %d bytes of console' % (', '.join(re.findall(r'RIP=([0-9a-f]+)', t)) or '?', ''.join(re.findall(r'HLT=(\d)', t)) or '?', size)
        code = self.p.poll()
        note('QEMU', lambda: 'ended with %s' % code if code is not None else self.monitor('info status', 1).split('info status')[-1])
        note("QEMU's last words", lambda: tail('qemu-%s.log' % self.tag, 300) or 'none')
        note("the system's last words", lambda: tail('console-%s.log' % self.tag, 380) or 'none')
        note("the shell's line", lambda: repr(self.heard[-200:]) if self.heard else 'nothing was ever heard on it')
        if code is None:
            note('its processor', at)
            time.sleep(5)
            note('its processor 5 s later', at)
        note('this machine', lambda: 'load %s; %s; %d MB of disk free' % (tail('/proc/loadavg', 40).strip(), ', '.join(re.findall(r'(?:MemAvailable|SwapFree): +\d+ kB', tail('/proc/meminfo', 9999))), shutil.disk_usage('.').free >> 20))
        if code is None:
            # (QEMU's own picture only: picture() would go on to ask the system inside, which doesn't answer, for minutes)
            def shown():
                name = os.path.abspath('hearth-scratch-no-start-' + self.tag)
                self.monitor('screendump %s.ppm' % name, 3)
                straight(name + '.ppm')
                with open(name + '.png', 'wb') as f:
                    subprocess.run(['pnmtopng', name + '.ppm'], stdout=f, stderr=subprocess.DEVNULL)
                os.remove(name + '.ppm')
                return 'in ' + os.path.basename(name) + '.png'
            note('its screen', shown)

    def answers(self):
        if self.idle:
            self.idle = False
            self.idler.join()
        self.buf = self.heard = b''
        tries = 0
        end = time.time() + 240
        while time.time() < end:
            if self.p.poll() is not None:
                return False
            # (A shell that starts while this is on its way hears only the end of the line. One piece, so that end is no command: it said READY with
            # what's typed still shown once, and every answer after it had the question in it: run 51962992625.)
            # (Ctrl+C first: once the end that was heard had an odd quote in it, and the shell waited for the rest of it for ever, with every later
            # line inside it. The PC was up all along: run 52609970211's "it starts", found again as start 15 of 267 in run 52638539782.)
            # (And when it still says it waits for the rest of a line, what may be open is closed, one kind at a time, twice (one that wasn't open is opened by it): Ctrl+C alone didn't always end
            # it, runs 52755315226 and 52774517319. Only then: in a shell that's fine this would open a quote.)
            if self.heard.endswith(b'> '):
                self.sh.sendall((b"'\n", b"'\n", b'"\n', b'"\n', b'}\n')[tries % 5])
                tries += 1
            self.sh.sendall(b"\x03{ stty -echo 2>/dev/null && bind 'set enable-bracketed-paste off' 2>/dev/null; stty -echo && PS1= PS2= && echo '@@''READY'; }\n")
            self.sh.settimeout(3)
            try:
                while b'@@READY' not in self.buf:
                    d = self.sh.recv(65536)
                    if not d:
                        return False
                    self.buf += d
                self.buf = b''
                time.sleep(0.5)
                self.sh.setblocking(False)
                try:
                    while self.sh.recv(65536):
                        pass
                except OSError:
                    pass
                return True
            except socket.timeout:
                self.heard = (self.heard + self.buf)[-2000:]
                self.buf = b''
        return False

    def run(self, cmd, limit=60):
        """Runs something as root inside; (what it said, its code)."""
        mark = '@@%d' % random.randint(10 ** 6, 10 ** 7)
        self.sh.setblocking(True)
        self.sh.settimeout(limit)
        buf = b''
        try:
            self.sh.sendall(('{ %s\n} 2>&1 </dev/null; echo "%s""=$?"\n' % (cmd, mark)).encode())
            while not re.search(mark.encode() + rb'=\d+\r?\n', buf):      # (the whole number: half of one left the rest for the next answer)
                more = self.sh.recv(65536)
                if not more:        # (the virtual PC is off: nothing more comes, ever)
                    return buf.decode(errors='replace'), 125
                buf += more
        except (socket.timeout, OSError):
            return buf.decode(errors='replace'), 124
        except OSError:
            return buf.decode(errors='replace'), 125
        # (what the shell's line editor says about pasting isn't the answer)
        t = re.sub(r'\x1b\[\?2004[hl]', '', buf.decode(errors='replace').replace('\r', ''))
        m = re.search(mark + r'=(\d+)\n', t)
        return t[:m.start()].strip(), int(m[1])

    def let_it(self, seconds):
        """Waits while it restarts, reading what the shell's line says: the firmware writes there too, and stops when nobody reads."""
        end = time.time() + seconds
        self.sh.setblocking(True)
        while time.time() < end:
            self.sh.settimeout(max(end - time.time(), 0.1))
            try:
                if not self.sh.recv(65536):
                    return
            except OSError:
                return

    def until(self, cmd, limit, every=1.0):
        end = time.time() + limit
        while time.time() < end:
            t, code = self.run(cmd)
            if code == 0:
                return True
            time.sleep(every)
        return False
