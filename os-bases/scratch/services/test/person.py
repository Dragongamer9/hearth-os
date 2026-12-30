#!/usr/bin/env python3
"""The services used by a normal person (not root) in their own session: tests.d/24-services-person.sh. Makes the account at the
first start's page, then does what Settings, Files and Hearth Disks do: Wi-Fi, time zone, volume, Bluetooth, sticks (writing,
closing, renaming, formatting), printers, the internal drives (a password), Hearth's own drive (never), restart and turning off.

  person.py OUT DATA_DISK STICK SPARE NVME"""
import os
import random
import string
import subprocess
import sys
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(here, '..', '..', 'session'))
from pc import Pc, check, fails, say  # noqa: E402

OUT, DISK, STICK, SPARE, NVME = sys.argv[1:6]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(9)) + str(random.randint(10, 99))
pc = Pc('person', ['-kernel', OUT + '/bzImage', '-initrd', OUT + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1 hearth.desktop=before',
                   '-device', 'qemu-xhci,id=x', '-drive', 'if=none,id=st,format=raw,file=' + STICK, '-device', 'usb-storage,id=stick,drive=st,removable=on,bus=x.0,serial=HEARTHSTICK',
                   '-drive', 'if=none,id=sp,format=raw,file=' + SPARE, '-device', 'ide-hd,drive=sp,serial=HEARTHSPARE,bus=ide.0',
                   '-drive', 'if=none,id=nv,format=raw,file=' + NVME, '-device', 'nvme,drive=nv,serial=HEARTHNVME'], [DISK])
n = 0


def me(script, limit=90, wait=True):
    """Runs a script as the person, inside their own logind session (what polkit looks at). (what it said, its code)"""
    global n
    n += 1
    name = 'p-%d' % n
    pc.run("cat > /tmp/%s.sh <<'HEARTH-END'\n%s\nHEARTH-END\nchmod 755 /tmp/%s.sh" % (name, script, name))
    go = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; systemd-run --user --quiet --unit=%s %s /bin/bash /tmp/%s.sh' % (name, '--wait' if wait else '', name)
    code = pc.run("timeout -k 3 %d su -s /bin/sh -c '%s' chris" % (limit, go), limit + 20)[1]
    log = '/home/chris/.local/state/hearth/log/%s.log' % name
    return (pc.run('cat ' + log)[0], code) if wait else log


def disks(dev, method, *args, ask=False):
    return "gdbus call --system %s--timeout 120 --dest org.freedesktop.UDisks2 --object-path /org/freedesktop/UDisks2/%s --method org.freedesktop.UDisks2.%s %s 2>&1" % ('--interactive ' if ask else '', dev, method, ' '.join("'%s'" % a for a in args))


def finish():
    if pc.p.poll() is None:
        for f in ('drives', 'system', 'network', 'polkit', 'login', 'greeter', 'printing', 'bluetooth', 'hearth-init', 'syslog'):
            print('\n===== %s\n%s' % (f, pc.run('tail -n 25 /run/log/%s.log' % f)[0][-3500:]), flush=True)
        print(pc.run('cat /run/hearth/drives.json; lsblk -o NAME,SIZE,FSTYPE,LABEL,SERIAL,MOUNTPOINT; id chris; loginctl list-sessions; tail -20 /home/chris/.local/share/nimbus/session.log')[0][-5000:])
        pc.p.kill()
    print('person: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if not check('it starts', pc.listen()):
    pc.p.kill()
    print(open('console-person.log', errors='replace').read()[-5000:])
    finish()
if not check('the first start\'s page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120)):
    finish()
time.sleep(4)
pc.type('Chris Test')
pc.key('ret', 'ret')
pc.type(PASSWORD)
pc.key('ret')
pc.type(PASSWORD)
time.sleep(1)
pc.key('ret')
if not check('the account is made and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 180)):
    pc.picture('services-person-no-desktop')
    finish()
time.sleep(10)
check('it runs things as the person, in their session', me('id -u; loginctl show-session "$(loginctl list-sessions --no-legend | awk \'$3=="chris"{print $1; exit}\')" -p Active --value')[0].split() == ['1000', 'yes'])


def dev(serial):
    return pc.run('lsblk -dno NAME,SERIAL | awk \'$2=="%s"{print $1}\'' % serial)[0].strip()


stick, spare, nvme = pc.run('basename "$(ls -d /sys/bus/usb/devices/*/*/host*/target*/*/block/sd* | head -1)"')[0].strip(), dev('HEARTHSPARE'), dev('HEARTHNVME')
own = pc.run("lsblk -rno NAME,PARTLABEL | awk '$2==\"HEARTH-DATA\"{print $1}'")[0].strip()
say(pc.run('udevadm info -q property /dev/%s | grep -E "ID_|USEC"' % stick)[0].replace('\n', ' '))
say('stick %s, spare %s, nvme %s, Hearth\'s own %s' % (stick, spare, nvme, own))
if not check('the four drives are there', all((stick, spare, nvme, own))):
    finish()


def place(d):
    return pc.run('findmnt -rno TARGET /dev/%s | head -1' % d)[0].strip()


def opened(d, limit=30):
    pc.until('findmnt -rno TARGET /dev/%s' % d, limit)
    return place(d)


def files_on(d, kind):
    at = opened(d)
    if not check('a %s stick opens by itself' % kind, at.startswith('/run/media/'), at):
        return at
    t = me("cd '%s' && echo mine > 'my file.txt' && mkdir -p new/folder && mv 'my file.txt' new/ && cat 'new/my file.txt' && stat -c %%U new && rm -r new" % at)
    check('and it\'s the person\'s: they write, move and delete on it', t[1] == 0 and t[0].split() == ['mine', 'chris'], t)
    o = pc.run('findmnt -rno OPTIONS /dev/%s' % d)[0].split(',')
    check('nothing on it can gain rights (nosuid, nodev)', 'nosuid' in o and 'nodev' in o, o)
    return at


# ---------------------------------------------------------------- (1) sticks belong to who's signed in
at = files_on(stick + '1', 'FAT32')
check('what was on it is there', 'Hello' in me("cat '%s/hello.txt'" % at)[0])

# ---------------------------------------------------------------- (2) what a person does without a password
t = me('for i in 1 2 3; do wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.35 && break; sleep 2; done; wpctl get-volume @DEFAULT_AUDIO_SINK@; wpctl set-mute @DEFAULT_AUDIO_SINK@ 1; wpctl get-volume @DEFAULT_AUDIO_SINK@; wpctl set-mute @DEFAULT_AUDIO_SINK@ 0')
check('the volume, and mute', '0.35' in t[0] and 'MUTED' in t[0], t)
t = me('pkexec /usr/libexec/nimbus/hearth-admin timezone America/Chicago; timedatectl show -p Timezone --value')
check('the time zone, the way Settings sets it', t[0].split()[-1:] == ['America/Chicago'], t)
t = me('powerprofilesctl set balanced; powerprofilesctl get; hostnamectl hostname; localectl status')
check('the power mode is set, and this PC\'s name and language answer', t[0].split()[:1] == ['balanced'] and 'LANG=' in t[0], t)
street = pc.run('T=/tmp/street; mkdir -p $T; . /usr/lib/hearth-test/street.sh; street_up && lane_up', 90)
check('(a pretend access point and printer)', street[1] == 0, street)
seen = 'nmcli device wifi rescan 2>/dev/null; nmcli -t -f SSID device wifi list | grep -x "Hearth Test"'
check('Wi-Fi: the networks are listed', pc.until(seen, 40, 2))
t = me('nmcli -w 45 device wifi connect "Hearth Test" password "correct horse" 2>&1; ping -c 1 -W 3 -I wlan0 10.77.0.1 >/dev/null && echo there; nmcli radio wifi off; nmcli radio wifi; nmcli radio wifi on; nmcli radio wifi')
check('Wi-Fi: joined, off, and on again', 'there' in t[0] and 'disabled' in t[0] and t[0].split()[-1] == 'enabled', t)
pc.run('/sbin/modprobe hci_vhci; /usr/lib/hearth-test/btvirt -l1 >/tmp/bt.log 2>&1 &')
pc.until('bluetoothctl show | grep -q Controller', 40)
t = me('bluetoothctl power off >/dev/null; bluetoothctl show | grep Powered:; bluetoothctl power on >/dev/null; sleep 1; bluetoothctl show | grep Powered:')
check('Bluetooth: off and on', t[0].split() == ['Powered:', 'no', 'Powered:', 'yes'], (t, pc.run('cat /tmp/bt.log; ls /sys/class/bluetooth; bluetoothctl show; tail -5 /run/log/bluetooth.log')))

# ---------------------------------------------------------------- (4) a printer
t = me('pkexec /usr/libexec/nimbus/hearth-admin printer-discover')
check('Settings finds the printer on the network', 'Den Printer 2.0' in t[0] and 'street-printer.local' in t[0], t)
t = me('pkexec /usr/libexec/nimbus/hearth-admin printer-add Den ipp://street-printer.local:8631/ipp/print --info "Den Printer"; lpstat -p Den; echo Hello from Chris > ~/page.txt; lp -d Den ~/page.txt; lpstat -W completed -o Den')
check('Settings adds it, and the person prints', pc.until('[ -n "$(find /tmp/street/spool -type f -size +0)" ]', 60), t[0] + pc.run('tail -5 /var/log/cups/error_log; lpstat -l -p Den')[0])
check('somebody else\'s print jobs aren\'t readable', me('ls /var/spool/cups')[1] != 0)

# ---------------------------------------------------------------- (3) Hearth Disks: sticks without a password, internal drives with one
s1 = 'block_devices/' + stick + '1'
t = me(disks(s1, 'Filesystem.SetLabel', 'CHRIS', '{}'))
check('a stick is renamed (closed first when it has to be)', t[1] == 0 or 'closed' in t[0] or 'busy' in t[0] or 'open' in t[0], t)
t = me('udisksctl unmount -b /dev/%s1; ' % stick + disks(s1, 'Filesystem.SetLabel', 'CHRIS', '{}'))
check('a closed stick is renamed', t[1] == 0 and pc.run('blkid -p -s LABEL -o value /dev/%s1' % stick)[0] == 'CHRIS', t)
t = me(disks(s1, 'Filesystem.Check', '{}'))
check('and checked', '(true,)' in t[0], t)
for fs, kind in (('exfat', 'exFAT'), ('ntfs', 'NTFS'), ('ext4', 'ext4'), ('btrfs', 'Btrfs'), ('vfat', 'FAT32')):
    t = me(disks(s1, 'Block.Format', fs, "{\"label\": <\"NEW\">, \"take-ownership\": <true>, \"update-partition-type\": <true>}"), 150)
    if check('a stick is formatted as ' + kind, t[1] == 0 and pc.run('blkid -p -s TYPE -o value /dev/%s1' % stick)[0] == fs, t):
        files_on(stick + '1', kind)
whole = 'block_devices/' + stick
t = me(disks(whole, 'Block.Format', 'gpt', '{}') + ' && ' + disks(whole, 'PartitionTable.CreatePartitionAndFormat', 'uint64 1048576', 'uint64 0', '', '', '{}', 'exfat', '{"label": <"WHOLE">}').replace("'uint64 1048576' 'uint64 0'", '1048576 0'), 150)
check('a whole stick is erased and made new', t[1] == 0 and pc.run('blkid -p -s LABEL -o value /dev/%s1' % stick)[0] == 'WHOLE', t)
files_on(stick + '1', 'new')

before = pc.run('sha256sum < /dev/%s; sha256sum < /dev/%s' % (spare, nvme), 120)[0]
t = me(disks('block_devices/' + spare, 'Block.Format', 'gpt', '{"auth.no_user_interaction": <true>}'))
check('an internal drive isn\'t erased without a password', t[1] != 0 and 'Not authorized' in t[0], t)
log = me(disks('block_devices/' + spare, 'Block.Format', 'gpt', '{}', ask=True) + '; echo "ended $?"', wait=False)
time.sleep(6)
pc.picture('services-person-password')
pc.type('wrong1')
pc.key('ret')
time.sleep(6)
check('nor with a wrong one', pc.run('sha256sum < /dev/%s; sha256sum < /dev/%s' % (spare, nvme), 120)[0] == before)
pc.type(PASSWORD)
pc.key('ret')
check('with the right one it is', pc.until('grep -q "ended 0" ' + log, 30) and pc.run('blkid -p -s PTTYPE -o value /dev/' + spare)[0] == 'gpt', pc.run('cat ' + log)[0])
mine = own.rstrip('0123456789')
for d in (mine, own):
    for who, t in (('an administrator (root)', pc.run(disks('block_devices/' + d, 'Block.Format', 'empty' if d == mine else 'ext4', '{}'))), ('the person', me(disks('block_devices/' + d, 'Block.Format', 'empty' if d == mine else 'ext4', '{"auth.no_user_interaction": <true>}')))):
        check('the drive Hearth runs from (%s) isn\'t erased, whoever asks: %s' % (d, who), t[1] != 0 and ('Hearth runs from' in t[0] or (who == 'the person' and 'Not authorized' in t[0])), t)
for what, t in (('taking a partition away', disks('block_devices/' + own, 'Partition.Delete', '{}')), ('a new name', disks('block_devices/' + own, 'Filesystem.SetLabel', 'X', '{}')),
                ('a new partition', disks('block_devices/' + mine, 'PartitionTable.CreatePartition', 'A', 'B', '', '', '{}').replace("'A' 'B'", '1048576 1048576'))):
    r = pc.run(t)
    check('nor changed (%s)' % what, r[1] != 0 and 'Hearth runs from' in r[0], r)
check('and it still holds what it did', pc.run('blkid -p -s LABEL -o value /dev/%s; [ -d /home/chris ] && echo home' % own)[0].split() == ['HEARTH-DATA', 'home'])
drives = pc.run("busctl --list tree org.freedesktop.UDisks2 | grep /drives/")[0].split()
health = {d.split('/')[-1]: pc.run("gdbus introspect --system --only-properties --dest org.freedesktop.UDisks2 --object-path %s | cat" % d)[0] for d in drives}
check('an NVMe drive\'s health is read', any('SmartUpdated = ' in v and 'NVMe.Controller' in v and 'SmartTemperature' in v for v in health.values()), str(health)[:1500])
check('and a SATA drive\'s', any('SmartFailing = false' in v and 'Drive.Ata' in v for v in health.values()), pc.run('smartctl -a -j /dev/%s | head -40' % spare)[0] + str(health)[:3000])

# ---------------------------------------------------------------- closing a stick, and pulling it out
at = opened(stick + '1')
t = me("udisksctl unmount -b /dev/%s1 && udisksctl power-off -b /dev/%s" % (stick, stick))
check('a stick is closed and turned off without a password', t[1] == 0 and place(stick + '1') == '', t)
time.sleep(4)
check('and doesn\'t open again by itself', place(stick + '1') == '')
pc.monitor('device_del stick')
check('pulled out, it\'s gone from the list', pc.until('! grep -q "/dev/%s" /run/hearth/drives.json' % stick, 20) and pc.run('ls -d "%s"' % at)[1] != 0, pc.run('cat /run/hearth/drives.json')[0])

# ---------------------------------------------------------------- what needs a password asks for one
for what, cmd in (('a new name for this PC', 'hostnamectl hostname Den-PC'), ('another language for everybody', 'localectl set-locale LANG=es_US.UTF-8'), ('another person\'s account', 'pkexec /usr/libexec/nimbus/hearth-admin user-add eve admin'), ('turning the firewall off', 'pkexec /usr/libexec/nimbus/hearth-admin firewall-off'), ('a root shell', 'pkexec /bin/id -u')):
    log = me(cmd + '; echo "ended $?"', wait=False)
    time.sleep(5)
    waiting = 'ended' not in pc.run('cat ' + log)[0]
    pc.key('esc')
    check('%s asks for a password, and Cancel means no' % what, waiting and pc.until('grep -q ended ' + log, 20) and 'ended 0' not in pc.run('cat ' + log)[0], pc.run('cat ' + log)[0])
check('the firewall is still on', 'Status: active' in pc.run('ufw status')[0])
t = me('ufw disable; cat /etc/shadow; kill -9 1; echo x > /etc/hearth-x; mount -o remount,rw / ; date -s "2001-01-01"')
check('without one, a person can\'t do an administrator\'s things', 'Status: active' in pc.run('ufw status')[0] and pc.run('[ -e /etc/hearth-x ]')[1] != 0 and '$6$' not in t[0] and pc.run('date +%Y')[0] != '2001', t)

# ---------------------------------------------------------------- restart, and turn off
mark = os.path.getsize('console-person.log')
me('systemctl reboot', wait=False)
end, again = time.time() + 120, False
while time.time() < end and not again:
    again = b'is up' in open('console-person.log', 'rb').read()[mark:]
    time.sleep(1)
if check('the person restarts the PC', again) and pc.listen():
    pc.until('ls /run/user/*/hearth-greeter-ready', 120)
    check('the time zone, the Wi-Fi and the printer are kept', all(x in pc.run('timedatectl show -p Timezone --value; ls /var/lib/NetworkManager/system-connections; lpstat -p')[0] for x in ('America/Chicago', 'Hearth Test', 'printer Den')), pc.run('ls -la /etc/cups; lpstat -p')[0])
    time.sleep(4)
    pc.type(PASSWORD)
    pc.key('ret')
    if check('signed in again', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
        time.sleep(8)
        print('memory and what runs, at rest:\n' + pc.run('free -m; ps -eo rss,comm --sort=-rss | head -25')[0])
        me('systemctl poweroff', wait=False)
        try:
            pc.p.wait(90)
            check('and turns it off', True)
        except subprocess.TimeoutExpired:
            check('and turns it off', False)
finish()
