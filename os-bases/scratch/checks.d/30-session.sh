#!/bin/sh
# Signing in and the session, what can be checked without a screen (tests.d/30-session.sh uses it with one).
bad=0
no() { echo "WRONG: $*"; bad=1; }
# --- the service manager, through systemctl
for s in dbus logind polkit syslog; do systemctl is-active --quiet $s || no "$s isn't running: $(systemctl status $s | head -4 | tr '\n' ' ')"; done
[ "$(systemctl is-active nothing-here)" = inactive ] && ! systemctl is-active --quiet nothing-here || no "a service that isn't there"
printf 'run = /bin/sh -c "echo hello from a service; exec sleep 300"\nafter = dbus\n' > /etc/hearth/services/t-check.service
systemctl start t-check || no "systemctl start"
p=$(systemctl show -p MainPID --value t-check); [ "${p:-0}" -gt 1 ] && kill -0 "$p" || no "its process number ($p)"
journalctl -u t-check -n 5 | grep -q "hello from a service" || no "its log: $(journalctl -u t-check)"
[ "$(cat /sys/fs/cgroup/hearth/t-check/cgroup.procs | head -1)" = "$p" ] || no "it isn't in its own control group"
systemctl restart t-check; [ "$(systemctl show -p MainPID --value t-check)" != "$p" ] || no "systemctl restart"
systemctl stop t-check; systemctl is-active --quiet t-check && no "systemctl stop"
rm -f /etc/hearth/services/t-check.service
mkdir -p /etc/systemd/system; printf '[Unit]\nDescription=T\n[Service]\nType=oneshot\nExecStart=/bin/sh -c "echo %%n $A > /run/t-unit"\nEnvironment=A=b\n[Install]\nWantedBy=multi-user.target\n' > /etc/systemd/system/t-unit.service
systemctl daemon-reload; systemctl enable t-unit 2>/dev/null; [ "$(systemctl is-enabled t-unit)" = enabled ] || no "systemctl enable"
systemctl start t-unit && [ "$(cat /run/t-unit)" = "t-unit.service b" ] || no "a systemd unit file: $(cat /run/t-unit 2>&1)"
systemctl disable t-unit 2>/dev/null; [ "$(systemctl is-enabled t-unit)" = disabled ] || no "systemctl disable"; rm -f /etc/systemd/system/t-unit.service
# systemd-run --on-active waits (hearth-admin's safety net and the charger's rule count on it), and can be called off
rm -f /run/t-later /run/t-never
systemd-run --quiet --collect --no-block --unit=t-later --on-active=3 /bin/sh -c 'echo x >> /run/t-later' || no "systemd-run --on-active"
systemd-run --quiet --unit=t-later --on-active=3 /bin/sh -c 'echo x >> /run/t-later' 2>/dev/null && no "two waits under one name"
systemd-run --quiet --unit=t-never --on-active=3 /bin/sh -c 'echo x > /run/t-never' && systemctl stop t-never.timer || no "calling a wait off"
[ ! -e /run/t-later ] || no "systemd-run --on-active didn't wait"
n=0; while [ ! -e /run/t-later ] && [ $n -lt 15 ]; do sleep 1; n=$((n+1)); done; sleep 1
[ "$(cat /run/t-later 2>/dev/null)" = x ] || no "systemd-run --on-active ran it: $(cat /run/t-later 2>&1)"
[ ! -e /run/t-never ] || no "a wait that was called off ran anyway"
rm -f /run/t-later
# the charger's own rule, as udev runs it: nothing without a choice, one run a moment later with one
plug="$(sed -n 's/^SUBSYSTEM.*RUN+="\/bin\/sh -c .\(.*\).""*$/\1/p' /usr/lib/udev/rules.d/70-hearth-power-plug.rules)"
if [ -n "$plug" ]; then
  mkdir -p /etc/hearth; [ -e /etc/hearth/hardware.json ] && mv /etc/hearth/hardware.json /run/t-hardware
  sh -c "$plug"; systemctl is-active --quiet hearth-plug.timer && no "the charger starts something nobody chose"
  echo '{"power.plugged": "balanced"}' > /etc/hearth/hardware.json; sh -c "$plug"; sh -c "$plug"
  systemctl is-active --quiet hearth-plug.timer || no "the charger's rule doesn't start its helper"
  systemctl stop hearth-plug.timer; rm -f /etc/hearth/hardware.json; [ -e /run/t-hardware ] && mv /run/t-hardware /etc/hearth/hardware.json
elif [ -x /bin/python3 ]; then no "the charger's rule can't be read"; fi
# --- logind
loginctl list-seats --no-legend | grep -q seat0 || no "logind has no seat0"
busctl --system call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager CanPowerOff >/dev/null || no "logind doesn't answer on the bus"
# (what's here is put back at the end: the checks after this one find the PC as it was)
mkdir -p /run/t-etc; cp -a /etc/passwd /etc/group /etc/shadow /run/t-etc/
# --- accounts: none can sign in without being made; PAM lets the right password in and not a wrong one
grep -E '^(root|hearth|greeter|polkitd):[^!*]' /etc/shadow && no "a system account has a password"
[ "$(hearth-people list)" = "[]" ] || no "somebody has an account before the first start"
echo '{"name":"Bad Name","password":"x"}' | hearth-people first | grep -q error || no "a bad account name was taken"
echo '{"name":"tess","full":"Tess Check","password":"right horse","mode":"start"}' | hearth-people first | grep -q '"ok":true' || no "the first account"
echo '{"name":"second","password":"x"}' | hearth-people first | grep -q error || no "a second \"first\" account"
[ -d /home/tess/Documents ] && [ "$(stat -c %U /home/tess/Documents)" = tess ] || no "tess's folders: $(ls -la /home)"
printf 'right horse\0' | unix_chkpwd tess nullok || no "the right password"
printf 'wrong horse\0' | unix_chkpwd tess nullok && no "a wrong password was taken"
[ "$(printf 'right horse\n' | su -s /bin/sh -c 'sudo -S -k id -u' tess 2>/dev/null)" = 0 ] || no "sudo for an administrator: $(printf 'right horse\n' | su -s /bin/sh -c 'sudo -S -k id -u' tess 2>&1)"
[ "$(su -s /bin/sh -c 'sudo -n id -u' tess 2>/dev/null)" = 0 ] && no "sudo without a password"
echo 'tess:left horse' | chpasswd && printf 'left horse\0' | unix_chkpwd tess nullok || no "changing a password"
[ "$(runuser -u tess -- id -un)" = tess ] && [ "$(runuser -u tess -- id -G | tr ' ' '\n' | sort -n)" = "$(id -G tess | tr ' ' '\n' | sort -n)" ] || no "runuser: $(runuser -u tess -- id 2>&1), not $(id tess)"   # (the kernel sorts them)
su -s /bin/sh -c 'runuser -u root -- id -u' tess 2>/dev/null | grep -qx 0 && no "runuser let somebody who isn't root become root"
u=$(id -u tess); echo '{"old":"not it","new":"new horse"}' | PKEXEC_UID=$u /usr/libexec/nimbus/hearth-admin password 2>&1 | grep -q incorrect || no "Settings' password change took a wrong old one"
o="$(echo '{"old":"left horse","new":"new horse"}' | PKEXEC_UID=$u /usr/libexec/nimbus/hearth-admin password 2>&1)"; printf 'new horse\0' | unix_chkpwd tess nullok || no "Settings' password change: $o"
o="$(printf 'new horse\nown brown horse\nown brown horse\n' | su -s /bin/sh -c passwd tess 2>&1)"; printf 'own brown horse\0' | unix_chkpwd tess nullok || no "the person's own passwd: $o"
printf 'not it\nblack horse two\nblack horse two\n' | su -s /bin/sh -c passwd tess >/dev/null 2>&1; printf 'own brown horse\0' | unix_chkpwd tess nullok || no "passwd took a wrong old password"
useradd -m -c "Second One" second && usermod -aG audio second && id -nG second | grep -qw audio && userdel -r second || no "useradd, usermod, userdel"
cp -a /run/t-etc/passwd /run/t-etc/group /run/t-etc/shadow /etc/; rm -f /etc/hearth/signin.json /etc/hearth/signin.json.bak; [ -d /home/hearth ] || mv /home/tess /home/hearth; chown -R 1000:1000 /home/hearth
setsid -w sh -c 'exit 3'; [ $? = 3 ] || no "setsid (Game Mode's switch, Files and Settings opened from Mantel, Bazaar use it)"
for b in sudo su pkexec passwd unix_chkpwd; do [ "$(stat -c '%u %a' $(readlink -f $(command -v $b)))" = "0 4755" ] || no "$b's rights: $(stat -c '%u %a' $(readlink -f $(command -v $b)))"; done
# --- every program has its libraries
for b in greetd agreety sudo labwc Xwayland xkbcomp loginctl pkexec bash; do ldd_out=$(/lib64/ld-linux-x86-64.so.2 --list "$(readlink -f "$(command -v $b)")" 2>&1) || no "$b: $ldd_out"; case "$ldd_out" in *"not found"*) no "$b: $(echo "$ldd_out" | grep 'not found')" ;; esac; done
/usr/libexec/hearth/firebox --version || no "Firebox doesn't start"; labwc --version || no "labwc doesn't start"
Xwayland -version 2>&1 | head -1
bash -c 'a=(1 2 3); trap "echo bye" EXIT; [[ ${a[2]} == 3 ]] && echo "bash $BASH_VERSION"' || no "bash"
sh -n /usr/bin/nimbus-session || no "nimbus-session doesn't read"
[ $bad = 0 ]
