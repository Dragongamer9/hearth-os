#!/bin/bash
# Turning the screen by itself and auto-brightness: nothing runs on a PC without the sensors (this one has none), and with a pretend
# one, read the whole way: the kernel's device, udev, iio-sensor-proxy, and what hearth-screens makes of it.
wrong() { echo "65-sensors: WRONG: $1"; cat /tmp/sensor.log 2>/dev/null | tail -20; exit 1; }
[ -x /usr/libexec/iio-sensor-proxy ] || wrong "iio-sensor-proxy isn't in the system"
/bin/hearth-devices wait; sleep 2
ls /sys/bus/iio/devices/iio:device* >/dev/null 2>&1 && { echo "65-sensors: this PC has a sensor of its own: only looked at"; exit 0; }
pgrep -f /usr/libexec/iio-sensor-proxy >/dev/null && wrong "it runs on a PC without a sensor"
S=/usr/share/nimbus/desktop/shell/hearth-screens
python3 $S light | tee /tmp/light | grep -q '"sensor": false' || wrong "a light sensor on a PC without one: $(cat /tmp/light)"
mkdir -p /run/udev/rules.d
cat > /tmp/sensor.py <<'P'
import os, subprocess, sys, time
from evdev import UInput, AbsInfo, ecodes as e
def pad(name):
    a = AbsInfo(0, -512, 511, 0, 0, 0)
    return UInput({e.EV_ABS: [(e.ABS_X, a), (e.ABS_Y, a), (e.ABS_Z, a)]}, name=name, input_props=[e.INPUT_PROP_ACCELEROMETER])
def prop(ui):
    subprocess.run(['udevadm', 'settle', '-t', '10'])
    return subprocess.run(['udevadm', 'info', '-q', 'property', '-n', ui.device.path], capture_output=True, text=True).stdout
# A controller's motion sensor is never the PC's own.
c = pad('A pretend controller Motion Sensors'); p = prop(c)
if 'ID_INPUT_ACCELEROMETER=1' not in p: sys.exit("udev doesn't know an accelerometer: " + p)
if 'IIO_SENSOR_PROXY_TYPE=input-accel' in p: sys.exit("a controller's sensor would turn the screen: " + p)
c.close()
open('/run/udev/rules.d/99-test-sensor.rules', 'w').write('SUBSYSTEM=="input", KERNEL=="event*", ATTRS{name}=="A pretend PC sensor", ENV{IIO_SENSOR_PROXY_TYPE}="input-accel"\n')
subprocess.run(['udevadm', 'control', '--reload'])
ui = pad('A pretend PC sensor'); p = prop(ui)
if 'IIO_SENSOR_PROXY_TYPE=input-accel' not in p: sys.exit('the pretend sensor has no type: ' + p)
log = open('/tmp/sensor.log', 'w')
d = subprocess.Popen(['/usr/libexec/iio-sensor-proxy', '-v'], env=dict(os.environ, FAKE_LIGHT_SENSOR='1'), stdout=log, stderr=log)
sys.path.insert(0, '/usr/share/nimbus/desktop/shell')
import importlib.machinery, importlib.util
l = importlib.machinery.SourceFileLoader('hs', '/usr/share/nimbus/desktop/shell/hearth-screens')
hs = importlib.util.module_from_spec(importlib.util.spec_from_loader('hs', l)); l.exec_module(hs)
seen = {}
try:
    s = hs.ProxyLight()
    for _ in range(40):
        if s.prop('HasAccelerometer') is True: break
        time.sleep(0.25)
    else: sys.exit('iio-sensor-proxy found no accelerometer')
    if s._call(hs.PROXY[2], 'ClaimAccelerometer') is None: sys.exit("the sensor can't be claimed")
    for v in ((0, 255), (0, -255), (255, 0), (-255, 0)):
        ui.write(e.EV_ABS, e.ABS_X, v[0]); ui.write(e.EV_ABS, e.ABS_Y, v[1]); ui.write(e.EV_ABS, e.ABS_Z, 1); ui.syn()
        time.sleep(2.5); seen[v] = s.prop('AccelerometerOrientation')
    print('65-sensors: held four ways:', seen, '->', [hs.rotation_for(o, 'normal') for o in seen.values()])
    if sorted(str(x) for x in seen.values()) != ['bottom-up', 'left-up', 'normal', 'right-up']: sys.exit('not four different ways')
    print('65-sensors: a light sensor:', s.prop('HasAmbientLight'))
finally:
    d.terminate(); ui.close(); os.remove('/run/udev/rules.d/99-test-sensor.rules'); subprocess.run(['udevadm', 'control', '--reload'])
P
timeout 90 python3 /tmp/sensor.py || wrong "the pretend sensor"
echo "65-sensors: right"
