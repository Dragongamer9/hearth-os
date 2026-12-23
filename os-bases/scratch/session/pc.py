"""A virtual PC used the way a person uses one, for drive.py and drive_install.py: keys typed on its keyboard, pictures of its
screen, and a root shell on a line of its own (hearth.test.shell=ttyS1, only there because a test's start line asks for it)."""
import os
import random
import re
import socket
import subprocess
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


class Pc:
    def __init__(self, tag, boot, drives, gl=True, memory=9216):
        """gl: a graphics card that draws in 3D (the build machine's render node). boot: QEMU's words for what it starts from."""
        self.tag = tag
        for f in ('mon.sock', 'sh.sock'):
            if os.path.exists(f):
                os.remove(f)
        accel = ['-enable-kvm', '-cpu', 'host'] if os.access('/dev/kvm', os.W_OK) else []
        card = ['-display', 'egl-headless,rendernode=/dev/dri/renderD128', '-vga', 'none', '-device', 'virtio-gpu-gl-pci'] if gl else ['-display', 'none', '-vga', 'none', '-device', 'virtio-gpu-pci']
        disks = [w for d in drives for w in ('-drive', 'file=%s,format=raw,if=virtio,discard=unmap' % d)]
        self.p = subprocess.Popen(['qemu-system-x86_64'] + accel + ['-machine', 'q35', '-m', str(memory), '-smp', '4'] + card + [
            '-device', 'virtio-keyboard-pci', '-device', 'virtio-tablet-pci', '-serial', 'file:console-%s.log' % tag,
            '-chardev', 'socket,id=sh,path=sh.sock,server=on,wait=off', '-serial', 'chardev:sh', '-monitor', 'unix:mon.sock,server,nowait',
            '-nic', 'user,model=virtio-net-pci', '-device', 'intel-hda', '-device', 'hda-duplex'] + disks + boot, stderr=open('qemu-%s.log' % tag, 'w'))
        self.mon = self.connect('mon.sock')
        self.sh = self.connect('sh.sock')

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

    def monitor(self, line):
        self.mon.sendall(line.encode() + b'\n')
        time.sleep(0.05)
        self.mon.setblocking(False)
        try:
            while self.mon.recv(65536):
                pass
        except OSError:
            pass
        self.mon.setblocking(True)

    def key(self, *keys, wait=0.12):
        for k in keys:
            self.monitor('sendkey ' + k)
            time.sleep(wait)

    def type(self, text):
        for c in text:
            self.key({' ': 'spc', '-': 'minus', '.': 'dot'}.get(c, 'shift-' + c.lower() if c.isupper() else c), wait=0.07)

    def picture(self, name):
        ppm = name + '.ppm'
        if os.path.exists(ppm):
            os.remove(ppm)
        self.monitor('screendump ' + os.path.abspath(ppm))
        for _ in range(50):
            time.sleep(0.1)
            if os.path.exists(ppm) and os.path.getsize(ppm) > 1000:
                break
        time.sleep(0.5)
        if not os.path.exists(ppm):
            return check('a picture of the screen (%s)' % name, False)
        with open(name + '.png', 'wb') as f:
            subprocess.run(['pnmtopng', ppm], stdout=f, stderr=subprocess.DEVNULL)
        data = open(ppm, 'rb').read()[20:]
        os.remove(ppm)
        colours = len(set(data[i:i + 3] for i in range(0, len(data) - 3, 3001 * 3)))
        say('picture %s.png (%d different colours looked at)' % (name, colours))
        return colours

    def listen(self):
        """The shell answers (again): after a start or a restart."""
        self.buf = b''
        end = time.time() + 240
        while time.time() < end:
            if self.p.poll() is not None:
                return False
            self.sh.sendall(b"stty -echo 2>/dev/null; bind 'set enable-bracketed-paste off' 2>/dev/null; PS1= PS2=; echo '@@''READY'\n")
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
                self.buf = b''
        return False

    def run(self, cmd, limit=60):
        """Runs something as root inside; (what it said, its code)."""
        mark = '@@%d' % random.randint(10 ** 6, 10 ** 7)
        self.sh.setblocking(True)
        self.sh.settimeout(limit)
        self.sh.sendall(('{ %s\n} 2>&1 </dev/null; echo "%s""=$?"\n' % (cmd, mark)).encode())
        buf = b''
        try:
            while not re.search(mark.encode() + rb'=\d+', buf):
                buf += self.sh.recv(65536)
        except socket.timeout:
            return buf.decode(errors='replace'), 124
        t = buf.decode(errors='replace').replace('\r', '')
        m = re.search(mark + r'=(\d+)', t)
        return t[:m.start()].strip(), int(m[1])

    def until(self, cmd, limit, every=1.0):
        end = time.time() + limit
        while time.time() < end:
            t, code = self.run(cmd)
            if code == 0:
                return True
            time.sleep(every)
        return False
