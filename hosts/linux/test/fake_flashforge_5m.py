#!/usr/bin/env python3
"""A pretend Flashforge Adventurer 5M for the tests and CI's pictures (docs/PRINTERS.md): its local HTTP API (POST
/detail, /control, /uploadGcode, /printGcode with serialNumber + checkCode), its older text channel (~M601 S1, ~M115,
~M119, ~M27, ~M105, ~M146, ~M24/25/26, ~M28 size 0:/user/name + raw bytes + ~M29, ~M23, ~M602) and its discovery
answer (a 276-byte UDP packet: name, ports, PID 0x23, serial). Only what Hearth's helper uses, answering the way the
public descriptions say the printer does.

  fake_flashforge_5m.py HTTP_PORT TCP_PORT UDP_PORT [--printing] [--camera URL] [--no-http]
"""
import json
import re
import socket
import socketserver
import struct
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SERIAL = 'SNMOMC9900123'
CODE = '4f2a91c3'


class Printer:
    def __init__(self, printing=False, camera=''):
        self.lock = threading.Lock()
        self.status = 'printing' if printing else 'ready'
        self.progress = 0.62 if printing else 0.0
        self.layer, self.layers = (124, 200) if printing else (0, 0)
        self.left = 6480 if printing else 0
        self.file = 'quad-mech-base-plate.gcode' if printing else ''
        self.light = 'open'
        self.camera = camera
        self.files = {}
        self.log = []

    def detail(self):
        heat = self.status in ('printing', 'pause')
        return {'status': self.status, 'printProgress': self.progress, 'printLayer': self.layer, 'targetPrintLayer': self.layers,
                'estimatedTime': self.left, 'printDuration': 3600, 'printFileName': self.file, 'rightTemp': 219.6 if heat else 24.0,
                'rightTargetTemp': 220.0 if heat else 0.0, 'leftTemp': 0.0, 'leftTargetTemp': 0.0, 'platTemp': 59.8 if heat else 23.0,
                'platTargetTemp': 60.0 if heat else 0.0, 'cameraStreamUrl': self.camera, 'lightStatus': self.light, 'pid': '35',
                'name': 'Adventurer 5M', 'firmwareVersion': '3.2.7', 'chamberTemp': 0}

    def job(self, action):
        with self.lock:
            self.log.append(('job', action))
            if action == 'pause' and self.status == 'printing':
                self.status = 'pause'
            elif action == 'continue' and self.status == 'pause':
                self.status = 'printing'
            elif action == 'cancel' and self.status in ('printing', 'pause'):
                self.status, self.progress, self.file = 'cancel', 0.0, ''

    def start(self, name):
        with self.lock:
            self.status, self.progress, self.file, self.layer, self.layers, self.left = 'printing', 0.0, name, 1, 150, 4000


def http_handler(pr):
    class H(BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def reply(self, obj):
            b = json.dumps(obj).encode()
            self.send_response(200)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Content-Length', str(len(b)))
            self.end_headers()
            self.wfile.write(b)

        def authed(self, serial, code):
            if serial != SERIAL:
                return {'code': 1, 'message': 'SN is different'}
            if code != CODE:
                return {'code': 1, 'message': 'Access code is different'}
            return None

        def do_GET(self):
            # its camera (an MJPEG stream, as the printer's own on port 8080): one drawn picture, sent as a stream
            if self.path.startswith('/camera'):
                jpg = camera_jpeg(pr)
                if not jpg:
                    self.send_response(404)
                    self.end_headers()
                    return
                self.send_response(200)
                self.send_header('Content-Type', 'multipart/x-mixed-replace; boundary=frame')
                self.end_headers()
                try:
                    for _ in range(3):
                        self.wfile.write(b'--frame\r\nContent-Type: image/jpeg\r\nContent-Length: %d\r\n\r\n' % len(jpg) + jpg + b'\r\n')
                except OSError:
                    pass
                return
            self.send_response(404)
            self.end_headers()

        def do_POST(self):
            n = int(self.headers.get('Content-Length', '0'))
            raw = self.rfile.read(n)
            if self.path == '/uploadGcode':
                bad = self.authed(self.headers.get('serialNumber'), self.headers.get('checkCode'))
                if bad:
                    return self.reply(bad)
                m = re.search(rb'filename="([^"]+)"\r\nContent-Type: application/octet-stream\r\n\r\n(.*)\r\n--', raw, re.S)
                if not m or str(len(m.group(2))) != self.headers.get('fileSize'):
                    return self.reply({'code': -1, 'message': 'Parameters is error'})
                name = m.group(1).decode()
                pr.files[name] = m.group(2)
                pr.log.append(('upload', name, self.headers.get('printNow'), self.headers.get('levelingBeforePrint')))
                if self.headers.get('printNow') == 'true':
                    pr.start(name)
                return self.reply({'code': 0, 'message': 'Success'})
            try:
                body = json.loads(raw or b'{}')
            except ValueError:
                return self.reply({'code': -1, 'message': 'Parameters is error'})
            bad = self.authed(body.get('serialNumber'), body.get('checkCode'))
            if bad:
                return self.reply(bad)
            if self.path == '/detail':
                return self.reply({'code': 0, 'message': 'Success', 'detail': pr.detail()})
            if self.path == '/control':
                pl = body.get('payload', {})
                if pl.get('cmd') == 'jobCtl_cmd':
                    pr.job(pl.get('args', {}).get('action'))
                elif pl.get('cmd') == 'lightControl_cmd':
                    pr.light = pl.get('args', {}).get('status')
                    pr.log.append(('light', pr.light))
                return self.reply({'code': 0, 'message': 'Success'})
            self.send_response(404)
            self.end_headers()
    return H


def camera_jpeg(pr):
    """A picture like the printer's camera would send: the bed, a part half printed, the time. Needs Pillow."""
    try:
        from PIL import Image, ImageDraw
    except ImportError:
        return b''
    import io
    import time as _t
    im = Image.new('RGB', (640, 360), (28, 30, 34))
    d = ImageDraw.Draw(im)
    d.polygon([(90, 300), (550, 300), (480, 200), (160, 200)], fill=(60, 64, 70))
    h = int(90 * max(0.1, pr.progress))
    d.rectangle([270, 250 - h, 370, 250], fill=(230, 120, 40))
    d.rectangle([250, 40, 390, 70], fill=(90, 94, 100))
    d.line([(320, 70), (320, 250 - h)], fill=(200, 200, 200), width=3)
    d.text((16, 16), 'Adventurer 5M camera  ' + _t.strftime('%H:%M:%S'), fill=(240, 240, 240))
    b = io.BytesIO()
    im.save(b, 'JPEG', quality=85)
    return b.getvalue()


def tcp_handler(pr):
    class T(socketserver.StreamRequestHandler):
        def handle(self):
            def say(text):
                self.wfile.write(text.encode() + b'ok\r\n')
            while True:
                line = self.rfile.readline()
                if not line:
                    return
                c = line.decode(errors='replace').strip().lstrip('~')
                pr.log.append(('tcp', c.split(' ')[0]))
                if c.startswith('M601'):
                    say('CMD M601 Received.\r\nControl Success V2.1.\r\n')
                elif c.startswith('M602'):
                    say('CMD M602 Received.\r\nControl Release.\r\n')
                    return
                elif c.startswith('M115'):
                    say('CMD M115 Received.\r\nMachine Type: Flashforge Adventurer 5M\r\nMachine Name: Adventurer 5M\r\nFirmware: v3.2.7\r\nSN: %s\r\n' % SERIAL)
                elif c.startswith('M119'):
                    ms = {'printing': 'BUILDING_FROM_SD', 'pause': 'PAUSED', 'ready': 'READY'}.get(pr.status, 'READY')
                    say('CMD M119 Received.\r\nEndstop: X-max:0 Y-max:0 Z-min:0\r\nMachineStatus: %s\r\nMoveMode: %s\r\nStatus: S:1 L:0 J:0 F:0\r\nLED: %d\r\nCurrentFile: %s\r\n'
                        % (ms, 'PAUSED' if pr.status == 'pause' else 'READY', 1 if pr.light == 'open' else 0, pr.file))
                elif c.startswith('M27'):
                    say('CMD M27 Received.\r\nSD printing byte %d/100\r\nLayer: %d/%d\r\n' % (int(pr.progress * 100), pr.layer, pr.layers))
                elif c.startswith('M105'):
                    say('CMD M105 Received.\r\nT0:219.6/220.0 T1:0.0/0.0 B:59.8/60.0\r\n')
                elif c.startswith('M146'):
                    pr.light = 'close' if 'r0 ' in c else 'open'
                    say('CMD M146 Received.\r\n')
                elif c.startswith('M25'):
                    pr.job('pause')
                    say('CMD M25 Received.\r\n')
                elif c.startswith('M24'):
                    pr.job('continue')
                    say('CMD M24 Received.\r\n')
                elif c.startswith('M26'):
                    pr.job('cancel')
                    say('CMD M26 Received.\r\n')
                elif c.startswith('M28'):
                    m = re.match(r'M28 (\d+) 0:/user/(.+)', c)
                    say('CMD M28 Received.\r\nWriting to file: 0:/user/%s\r\n' % m.group(2))
                    data = self.rfile.read(int(m.group(1)))
                    pr.files[m.group(2)] = data
                elif c.startswith('M29'):
                    say('CMD M29 Received.\r\nDone saving file.\r\n')
                elif c.startswith('M23'):
                    name = c.split('0:/user/', 1)[1]
                    if name in pr.files:
                        pr.start(name)
                    say('CMD M23 Received.\r\nFile opened: %s\r\n' % name)
                else:
                    say('CMD %s Received.\r\n' % c.split(' ')[0])
    return T


def discovery_answer(name='Adventurer 5M', serial=SERIAL):
    b = bytearray(276)
    n = name.encode()[:127]
    b[0:len(n)] = n
    struct.pack_into('>HHHHHH', b, 0x84, 8899, 0x2B71, 0x23, 0, 0x5A02, 8898)
    s = serial.encode()[:127]
    b[0x92:0x92 + len(s)] = s
    return bytes(b)


class Fake:
    """Runs all three in this process (the tests) or as a program (CI's pictures)."""

    def __init__(self, http_port=0, tcp_port=0, udp_port=0, printing=False, camera='', http=True):
        self.pr = Printer(printing, camera)
        self.servers = []
        self.http = None
        if http:
            self.http = ThreadingHTTPServer(('127.0.0.1', http_port), http_handler(self.pr))
            self.servers.append(self.http)
        socketserver.ThreadingTCPServer.allow_reuse_address = True
        self.tcp = socketserver.ThreadingTCPServer(('127.0.0.1', tcp_port), tcp_handler(self.pr))
        self.servers.append(self.tcp)
        self.udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.udp.bind(('127.0.0.1', udp_port))
        self.http_port = self.http.server_address[1] if self.http else 0
        self.tcp_port = self.tcp.server_address[1]
        self.udp_port = self.udp.getsockname()[1]
        self.stop_udp = False
        for s in self.servers:
            threading.Thread(target=s.serve_forever, daemon=True).start()
        threading.Thread(target=self._udp, daemon=True).start()

    def _udp(self):
        self.udp.settimeout(0.2)
        while not self.stop_udp:
            try:
                _, addr = self.udp.recvfrom(1024)
            except OSError:
                continue
            self.udp.sendto(discovery_answer(), addr)

    def close(self):
        self.stop_udp = True
        for s in self.servers:
            s.shutdown()
            s.server_close()
        self.udp.close()


if __name__ == '__main__':
    a = sys.argv[1:]
    cam = a[a.index('--camera') + 1] if '--camera' in a else ''
    f = Fake(int(a[0]), int(a[1]), int(a[2]), '--printing' in a, cam, '--no-http' not in a)
    print('pretend Adventurer 5M on http %d, tcp %d, udp %d' % (f.http_port, f.tcp_port, f.udp_port), flush=True)
    threading.Event().wait()
